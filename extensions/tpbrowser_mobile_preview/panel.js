"use strict";

(function () {
  const MIN_WIDTH = 240;
  const MAX_WIDTH = 1440;
  const MIN_HEIGHT = 320;
  const MAX_HEIGHT = 2560;
  const widthInput = document.getElementById("mobile-preview-width");
  const heightInput = document.getElementById("mobile-preview-height");
  const status = document.getElementById("mobile-preview-status");

  function setStatus(message, isError) {
    status.textContent = message;
    status.style.color = isError ? "#c23b32" : "";
  }

  function sendToInspectedPage(command) {
    const payload = JSON.stringify(command);
    const expression = "(() => { const bridge = window.chrome && window.chrome.webview; " +
      "if (!bridge || typeof bridge.postMessage !== 'function') return 'bridge_unavailable'; " +
      "window.chrome.webview.postMessage(" + JSON.stringify(payload) + "); return 'sent'; })()";

    chrome.devtools.inspectedWindow.eval(expression, function (result, exceptionInfo) {
      if (exceptionInfo && exceptionInfo.isException) {
        setStatus("Không gửi được lệnh đến trang đang kiểm tra.", true);
        return;
      }
      if (result !== "sent") {
        setStatus("Không tìm thấy cầu nối IPC của TPbrowser trong trang này.", true);
        return;
      }
      setStatus(command.cmd === "clear_mobile_preview"
        ? "Đã gửi lệnh tắt mô phỏng."
        : "Đã gửi lệnh bật mô phỏng " + command.width + " × " + command.height + ".", false);
    });
  }

  function applySize(width, height) {
    if (!Number.isInteger(width) || width < MIN_WIDTH || width > MAX_WIDTH ||
        !Number.isInteger(height) || height < MIN_HEIGHT || height > MAX_HEIGHT) {
      setStatus("Kích thước không hợp lệ. Hãy kiểm tra giới hạn chiều rộng và chiều cao.", true);
      return;
    }
    widthInput.value = String(width);
    heightInput.value = String(height);
    sendToInspectedPage({ cmd: "set_mobile_preview", width: width, height: height });
  }

  document.querySelectorAll("[data-preset-width]").forEach(function (button) {
    button.addEventListener("click", function () {
      applySize(Number(button.dataset.presetWidth), Number(button.dataset.presetHeight));
    });
  });

  document.getElementById("mobile-preview-custom").addEventListener("click", function () {
    applySize(Number(widthInput.value), Number(heightInput.value));
  });

  document.getElementById("mobile-preview-clear").addEventListener("click", function () {
    sendToInspectedPage({ cmd: "clear_mobile_preview" });
  });
})();
