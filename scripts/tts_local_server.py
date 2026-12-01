"""TPbrowser local offline VieNeu-TTS streaming HTTP daemon.

Runs torch-free on CPU using VieNeu-TTS v3 Turbo (fp32 preferred, int8 fallback),
synthesizes complete natural sentences via `tts.infer(...)` so speech flows smoothly
without mid-word cuts, caches sentences in RAM, and shuts down cleanly on stdin EOF.
"""

from __future__ import annotations

import argparse
import base64
import hashlib
import io
import json
import os
import re
import socketserver
import sys
import threading
import wave
from collections import OrderedDict
from http.server import BaseHTTPRequestHandler
from pathlib import Path
from typing import Any, Dict, List, Optional

import numpy as np


def split_smooth_sentences(text: str, first_max: int = 120, next_max: int = 190) -> List[str]:
    """Split text into complete natural sentences/clauses without breaking words."""
    normalized = re.sub(r"\s+", " ", str(text or "")).strip()
    if not normalized:
        return []
    raw_sentences = [s.strip() for s in re.split(r"(?<=[.!?。;\n])\s+", normalized) if s.strip()]
    out: List[str] = []
    for s in raw_sentences:
        limit = first_max if not out else next_max
        if len(s) <= limit:
            out.append(s)
            continue
        clauses = [c.strip() for c in re.split(r"(?<=[,:])\s+", s) if c.strip()]
        cur = ""
        for cl in clauses:
            if not cur:
                cur = cl
            elif len(cur) + 1 + len(cl) <= limit:
                cur = f"{cur} {cl}"
            else:
                out.append(cur)
                limit = next_max
                cur = cl
        if cur:
            if len(cur) <= limit:
                out.append(cur)
            else:
                words = cur.split(" ")
                w_cur = ""
                for w in words:
                    if not w_cur:
                        w_cur = w
                    elif len(w_cur) + 1 + len(w) <= limit:
                        w_cur = f"{w_cur} {w}"
                    else:
                        out.append(w_cur)
                        limit = next_max
                        w_cur = w
                if w_cur:
                    out.append(w_cur)
    return out


def trim_silence_edges(pcm: np.ndarray, sample_rate: int = 48000, pad_ms: int = 35) -> np.ndarray:
    """Trim dead leading/trailing silence while keeping natural 35ms breathing room."""
    arr = np.asarray(pcm, dtype=np.float32).reshape(-1)
    if arr.size == 0:
        return arr
    nz = np.flatnonzero(np.abs(arr) > 0.0025)
    if nz.size == 0:
        return arr
    pad = int(sample_rate * pad_ms / 1000)
    start = max(0, int(nz[0]) - pad)
    end = min(arr.size, int(nz[-1]) + pad)
    return arr[start:end]


def float32_pcm_to_wav_data_url(pcm: np.ndarray, sample_rate: int = 48000) -> str:
    """Convert mono float32 numpy waveform [-1, 1] into a base64 WAV data URL."""
    clipped = np.clip(np.asarray(pcm, dtype=np.float32).reshape(-1), -1.0, 1.0)
    pcm16 = (clipped * 32767.0).astype("<i2")
    buf = io.BytesIO()
    with wave.open(buf, "wb") as wf:
        wf.setnchannels(1)
        wf.setsampwidth(2)
        wf.setframerate(int(sample_rate))
        wf.writeframes(pcm16.tobytes())
    b64 = base64.b64encode(buf.getvalue()).decode("ascii")
    return f"data:audio/wav;base64,{b64}"


class LocalTtsEngineState:
    """Manages VieNeu-TTS lifecycle, Nam Minh offline profile, sentence LRU cache, and stop flags."""

    def __init__(self, tts_dir: Path, cache_max: int = 96) -> None:
        self.tts_dir = tts_dir
        self.int8_dir = tts_dir / "onnx_int8"
        self.voice_file = tts_dir / "namminh_voice.json"
        self.ready_event = threading.Event()
        self.infer_lock = threading.Lock()
        self.state_lock = threading.Lock()
        self.active_session_id: int = 0
        self.load_error: Optional[str] = None
        self.tts: Any = None
        self.voice_arg: Any = "Thiện Minh"
        self.voice_label: str = "Nam Minh (Offline)"
        self.cache_max = max(16, cache_max)
        self.sentence_cache: "OrderedDict[str, tuple[str, float]]" = OrderedDict()

    def load_blocking(self) -> None:
        try:
            from vieneu import Vieneu

            tts = None
            try:
                tts = Vieneu(mode="v3turbo", backend="onnx", precision="fp32")
            except Exception:
                if (self.int8_dir / "config.json").is_file():
                    tts = Vieneu(
                        mode="v3turbo",
                        backend="onnx",
                        precision="int8",
                        onnx_dir=str(self.int8_dir),
                    )
                else:
                    raise

            voice_arg: Any = "Thiện Minh"
            voice_label = "Thiện Minh (Offline)"
            if self.voice_file.is_file():
                raw = json.loads(self.voice_file.read_text(encoding="utf-8"))
                emb = raw.get("speaker_emb")
                codes = raw.get("codes")
                if emb is not None:
                    voice_arg = {
                        "speaker_emb": np.asarray(emb, dtype=np.float32),
                        "codes": None if codes is None else np.asarray(codes, dtype=np.int64),
                    }
                    voice_label = "Nam Minh (Offline)"
            self.tts = tts
            self.voice_arg = voice_arg
            self.voice_label = voice_label
            try:
                _ = tts.infer("Chào.", voice=voice_arg, apply_watermark=False)
            except Exception:
                pass
        except Exception as exc:
            self.load_error = str(exc)
        finally:
            self.ready_event.set()

    def set_session(self, session_id: int) -> None:
        with self.state_lock:
            self.active_session_id = session_id

    def is_cancelled(self, session_id: int) -> bool:
        with self.state_lock:
            return session_id != 0 and self.active_session_id != session_id

    def cache_get(self, sent_key: str) -> Optional[tuple[str, float]]:
        with self.state_lock:
            if sent_key in self.sentence_cache:
                self.sentence_cache.move_to_end(sent_key)
                return self.sentence_cache[sent_key]
        return None

    def cache_put(self, sent_key: str, data_url: str, duration_sec: float) -> None:
        if not data_url:
            return
        with self.state_lock:
            self.sentence_cache[sent_key] = (data_url, duration_sec)
            self.sentence_cache.move_to_end(sent_key)
            while len(self.sentence_cache) > self.cache_max:
                self.sentence_cache.popitem(last=False)

    def synthesize_sentence(
        self, text: str, session_id: int
    ) -> Optional[tuple[str, float, bool]]:
        """Synthesize one Vietnamese sentence or hit cache; returns (data_url, duration_sec, cached)."""
        s_key = hashlib.sha256(text.encode("utf-8")).hexdigest()
        cached_val = self.cache_get(s_key)
        if cached_val is not None:
            return cached_val[0], cached_val[1], True
        if self.tts is None or self.is_cancelled(session_id):
            return None
        sample_rate = int(getattr(self.tts, "sample_rate", 48000) or 48000)
        with self.infer_lock:
            if self.is_cancelled(session_id):
                return None
            wav = self.tts.infer(
                text,
                voice=self.voice_arg,
                max_chars=220,
                apply_watermark=False,
            )
        if self.is_cancelled(session_id) or wav is None or len(wav) == 0:
            return None
        cleaned = trim_silence_edges(wav, sample_rate=sample_rate)
        duration_sec = round(float(len(cleaned)) / float(sample_rate), 3)
        durl = float32_pcm_to_wav_data_url(cleaned, sample_rate)
        self.cache_put(s_key, durl, duration_sec)
        return durl, duration_sec, False


class ThreadingLoopbackServer(socketserver.ThreadingMixIn, socketserver.TCPServer):
    allow_reuse_address = True
    daemon_threads = True


def make_handler(engine: LocalTtsEngineState, server_ref: Dict[str, Any]):
    class Handler(BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        def log_message(self, format: str, *args: Any) -> None:
            return

        def _send_json(self, code: int, payload: Dict[str, Any]) -> None:
            body = json.dumps(payload, ensure_ascii=False).encode("utf-8")
            self.send_response(code)
            self.send_header("Content-Type", "application/json; charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.send_header("Connection", "close")
            self.end_headers()
            self.wfile.write(body)
            self.wfile.flush()

        def do_GET(self) -> None:
            if self.path == "/health":
                self._send_json(
                    200,
                    {
                        "ready": engine.ready_event.is_set() and engine.tts is not None,
                        "voice": engine.voice_label,
                        "error": engine.load_error,
                    },
                )
                return
            self._send_json(404, {"error": "not_found"})

        def do_POST(self) -> None:
            length = int(self.headers.get("Content-Length", "0") or "0")
            raw_body = self.rfile.read(min(length, 2_000_000)) if length > 0 else b"{}"
            try:
                data = json.loads(raw_body.decode("utf-8"))
            except Exception:
                self._send_json(400, {"error": "invalid_json"})
                return

            if self.path == "/stop":
                engine.set_session(0)
                self._send_json(200, {"ok": True})
                return

            if self.path == "/shutdown":
                engine.set_session(0)
                self._send_json(200, {"ok": True})
                threading.Thread(target=lambda: server_ref["srv"].shutdown(), daemon=True).start()
                return

            if self.path != "/speak_stream":
                self._send_json(404, {"error": "not_found"})
                return

            session_id = int(data.get("session_id") or 0)

            text = str(data.get("text") or "").strip()
            sentences = split_smooth_sentences(text)
            if not sentences:
                self._send_json(400, {"error": "empty_text"})
                return

            engine.ready_event.wait(timeout=45.0)
            if engine.tts is None:
                self._send_json(503, {"error": engine.load_error or "model_not_ready"})
                return

            engine.set_session(session_id)
            total = len(sentences)

            self.send_response(200)
            self.send_header("Content-Type", "application/x-ndjson; charset=utf-8")
            self.send_header("Connection", "close")
            self.end_headers()

            sent_count = 0
            try:
                for idx, sent in enumerate(sentences):
                    if engine.is_cancelled(session_id):
                        break
                    res = engine.synthesize_sentence(sent, session_id)
                    if res is None:
                        if engine.is_cancelled(session_id):
                            break
                        continue
                    durl, dur_sec, is_cached = res
                    line = json.dumps(
                        {
                            "idx": sent_count,
                            "total": total,
                            "duration_sec": dur_sec,
                            "data_url": durl,
                            "cached": is_cached,
                        }
                    ) + "\n"
                    self.wfile.write(line.encode("utf-8"))
                    self.wfile.flush()
                    sent_count += 1
                done_line = json.dumps({"done": True, "total": sent_count}) + "\n"
                self.wfile.write(done_line.encode("utf-8"))
                self.wfile.flush()
            except (BrokenPipeError, ConnectionAbortedError, ConnectionResetError):
                return
            except Exception as exc:
                try:
                    err_line = json.dumps({"error": str(exc), "done": True, "total": sent_count}) + "\n"
                    self.wfile.write(err_line.encode("utf-8"))
                    self.wfile.flush()
                except Exception:
                    pass

    return Handler


def watch_parent_stdin(server_ref: Dict[str, Any]) -> None:
    try:
        while True:
            ch = sys.stdin.read(64)
            if not ch:
                break
    except Exception:
        pass
    try:
        if "srv" in server_ref:
            server_ref["srv"].shutdown()
    except Exception:
        pass
    os._exit(0)


def main() -> int:
    parser = argparse.ArgumentParser(description="TPbrowser local offline VieNeu-TTS server")
    parser.add_argument("--tts-dir", default="user_data/tts", help="Directory containing onnx_int8 and voice JSON")
    parser.add_argument("--port", type=int, default=0, help="Loopback TCP port (0 for ephemeral)")
    args = parser.parse_args()

    engine = LocalTtsEngineState(Path(args.tts_dir))
    server_ref: Dict[str, Any] = {}
    handler_cls = make_handler(engine, server_ref)
    srv = ThreadingLoopbackServer(("127.0.0.1", args.port), handler_cls)
    server_ref["srv"] = srv
    port = srv.server_address[1]

    threading.Thread(target=engine.load_blocking, daemon=True).start()
    threading.Thread(target=watch_parent_stdin, args=(server_ref,), daemon=True).start()

    print(f"TP_TTS_LISTENING {port}", flush=True)
    try:
        srv.serve_forever()
    finally:
        srv.server_close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
