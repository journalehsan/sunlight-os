"""Small Marionette client for the installed headless Firefox."""

import base64
import json
import os
from pathlib import Path
import socket
import subprocess
import tempfile
import time

PROFILE = {
    "browser.shell.checkDefaultBrowser": False,
    "browser.chrome.site_icons": False,
    "browser.startup.page": 0,
    "browser.zoom.siteSpecific": False,
    "browser.display.use_system_colors": False,
    "layout.css.devPixelsPerPx": "1.0",
    "intl.accept_languages": "en-US",
    "intl.locale.requested": "en-US",
    "ui.systemUsesDarkTheme": 0,
    "ui.prefersReducedMotion": 1,
    "ui.useOverlayScrollbars": 1,
    "network.proxy.type": 0,
    "network.captive-portal-service.enabled": False,
    "network.connectivity-service.enabled": False,
    "network.prefetch-next": False,
    "media.autoplay.default": 5,
}

SNAPSHOT = """
const [selectors, properties] = arguments;
const elements = {};
for (const selector of selectors) {
    elements[selector] = [...document.querySelectorAll(selector)].map(e => {
        const {x, y, width, height} = e.getBoundingClientRect();
        const style = getComputedStyle(e);
        return {
            tag: e.localName, parent: e.parentElement?.id ? '#' + e.parentElement.id : null, text: e.textContent.trim().slice(0, 250),
            attributes: Object.fromEntries([...e.attributes].map(a => [a.name, a.value])),
            rect: {x: x + scrollX, y: y + scrollY, width, height},
            style: Object.fromEntries(properties.map(p => [p, style.getPropertyValue(p)])),
            image: e instanceof HTMLImageElement ?
                {complete: e.complete, naturalWidth: e.naturalWidth} : null
        };
    });
}
const root = document.documentElement;
const scroller = document.scrollingElement || root;
const viewportElement = document.compatMode === 'BackCompat' ? document.body : root;
const nav = performance.getEntriesByType('navigation')[0];
return {
    url: location.href, viewport: [innerWidth, innerHeight],
    layout_viewport: [viewportElement.clientWidth, viewportElement.clientHeight],
    compat_mode: document.compatMode,
    scale: devicePixelRatio, scroll: [scrollX, scrollY],
    dark: matchMedia('(prefers-color-scheme: dark)').matches,
    reduced_motion: matchMedia('(prefers-reduced-motion: reduce)').matches,
    locale: navigator.language, ready_state: document.readyState,
    elements, node_count: document.querySelectorAll('*').length,
    scroll_size: [scroller.scrollWidth, scroller.scrollHeight],
    resources: performance.getEntriesByType('resource').map(e => e.toJSON()),
    navigation_timing_ms: nav ? nav.toJSON() : null
};
"""

SETTLE = """
const done = arguments[arguments.length - 1];
const nextFrame = () => new Promise(resolve => requestAnimationFrame(resolve));
(async () => {
    await Promise.all([document.fonts.ready, ...[...document.images].map(
        image => image.decode().catch(() => undefined)
    )]);
    await nextFrame();
    const finite = document.getAnimations().filter(animation =>
        animation.playState === 'running' &&
        Number.isFinite(animation.effect?.getComputedTiming().endTime)
    );
    await Promise.allSettled(finite.map(animation => animation.finished));
    await nextFrame();
    await nextFrame();
    done(finite.length);
})();
"""

KEYS = {"enter": "\ue007", "backspace": "\ue003", "space": "\ue00d"}


class Firefox:
    def __init__(self, binary, log, javascript=True):
        self.binary = binary
        self.log = log
        self.preferences = PROFILE | {"javascript.enabled": javascript}
        self.sequence = 0

    def __enter__(self):
        self.profile = tempfile.TemporaryDirectory(prefix="gf-firefox-")
        with socket.socket() as listener:
            listener.bind(("127.0.0.1", 0))
            port = listener.getsockname()[1]
        preferences = self.preferences | {"marionette.port": port}
        Path(self.profile.name, "user.js").write_text(
            "".join(f"user_pref({json.dumps(key)}, {json.dumps(value)});\n"
                    for key, value in preferences.items())
        )
        self.socket = None
        self.stream = None
        self.process = None
        try:
            with self.log.open("wb") as log:
                self.process = subprocess.Popen(
                    [self.binary, "--headless", "--no-remote", "--profile", self.profile.name,
                     "--marionette", "about:blank"],
                    stdout=log, stderr=subprocess.STDOUT,
                    env=os.environ | {"MOZ_HEADLESS": "1", "TZ": "UTC", "LC_ALL": "C.UTF-8"},
                )
            deadline = time.monotonic() + 25
            while self.socket is None:
                try:
                    self.socket = socket.create_connection(("127.0.0.1", port), timeout=20)
                except ConnectionRefusedError:
                    if self.process.poll() is not None or time.monotonic() >= deadline:
                        raise RuntimeError(f"Firefox Marionette did not start. See {self.log}")
                    time.sleep(0.1)
            self.stream = self.socket.makefile("rb")
            greeting = self.receive()
            if greeting.get("marionetteProtocol") != 3:
                raise RuntimeError(f"Unsupported Marionette handshake {greeting!r}")
            self.session = self.call("WebDriver:NewSession", capabilities={
                "alwaysMatch": {"acceptInsecureCerts": False, "pageLoadStrategy": "normal"},
            })
            self.call("WebDriver:SetTimeouts", pageLoad=12000, script=10000, implicit=0)
            return self
        except BaseException:
            self.__exit__()
            raise

    def __exit__(self, *_):
        if self.stream:
            self.stream.close()
        if self.socket:
            self.socket.close()
        if self.process and self.process.poll() is None:
            self.process.terminate()
            try:
                self.process.wait(timeout=10)
            except subprocess.TimeoutExpired:
                self.process.kill()
                self.process.wait()
        self.profile.cleanup()

    def receive(self):
        length = bytearray()
        while len(length) <= 10:
            byte = self.stream.read(1)
            if byte == b":" and length:
                size = int(length)
                if size <= 32 * 1024 * 1024:
                    return json.loads(self.stream.read(size))
                break
            if not byte.isdigit():
                break
            length.extend(byte)
        raise RuntimeError("Invalid or truncated Marionette frame")

    def call(self, command, **params):
        self.sequence += 1
        data = json.dumps([0, self.sequence, command, params]).encode()
        self.socket.sendall(str(len(data)).encode() + b":" + data)
        kind, sequence, error, result = self.receive()
        if (kind, sequence) != (1, self.sequence) or error:
            raise RuntimeError(f"{command}: {error or 'unexpected response'}")
        return result

    def execute(self, script, *args, async_=False):
        command = "ExecuteAsyncScript" if async_ else "ExecuteScript"
        return self.call(f"WebDriver:{command}", script=script, args=list(args),
                         newSandbox=True, sandbox=None)["value"]

    def viewport(self, width, height):
        for _ in range(4):
            inner = self.execute("return [innerWidth, innerHeight]")
            if inner == [width, height]:
                return
            outer = self.call("WebDriver:GetWindowRect")
            self.call("WebDriver:SetWindowRect", width=outer["width"] + width - inner[0],
                      height=outer["height"] + height - inner[1])
        raise RuntimeError(f"Firefox could not establish a {width} x {height} content viewport")

    def navigate(self, url):
        self.call("WebDriver:Navigate", url=url)

    def action(self, step):
        operation = step["op"]
        if operation in {"click", "text", "key"}:
            match = self.call("WebDriver:FindElement", using="css selector", value=step["selector"])
            element = match["value"]["element-6066-11e4-a52e-4f735466cecf"]
            if operation == "click":
                self.call("WebDriver:ElementClick", id=element)
            else:
                value = step["text"] if operation == "text" else KEYS[step["key"]]
                self.call("WebDriver:ElementSendKeys", id=element, text=value, value=list(value))
        elif operation == "reload":
            self.call("WebDriver:Refresh")
        elif operation == "scroll":
            self.execute("scrollTo(0, arguments[0])", step["y"])
        else:
            raise ValueError(f"unsupported Firefox interaction {operation}")

    def capture(self, directory, selectors, properties):
        started = time.monotonic_ns()
        transitions = self.execute(SETTLE, async_=True)
        metadata = self.execute(SNAPSHOT, selectors, properties)
        metadata["finite_animations_waited"] = transitions
        metadata["settlement_and_inspection_us"] = (time.monotonic_ns() - started) // 1000
        frame = self.call("WebDriver:TakeScreenshot", full=False)["value"]
        (directory / "firefox.png").write_bytes(base64.b64decode(frame, validate=True))
        return metadata
