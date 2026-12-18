"""Local browser checks on the built fictional preview, not human usability or accessibility certification."""
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from threading import Thread
from urllib.parse import urlsplit
import os
import unittest
from playwright.sync_api import sync_playwright, expect

ROOT = Path(__file__).resolve().parents[1] / "docs" / "public-preview"

class QuietHandler(SimpleHTTPRequestHandler):
    def log_message(self, *_args):
        pass

class Preview(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if not (ROOT / "pkg/lre_wasm_bg.wasm").is_file():
            raise RuntimeError("Build the real WASM preview before browser acceptance")
        cls.server = ThreadingHTTPServer(("127.0.0.1", 0), partial(QuietHandler, directory=str(ROOT)))
        cls.origin = f"http://127.0.0.1:{cls.server.server_port}"
        cls.thread = Thread(target=cls.server.serve_forever, daemon=True)
        cls.thread.start()
        cls.pw = sync_playwright().start()
        executable = os.environ.get("LRE_CHROMIUM_EXECUTABLE")
        cls.browser = cls.pw.chromium.launch(**({"executable_path": executable} if executable else {}))

    @classmethod
    def tearDownClass(cls):
        cls.browser.close()
        cls.pw.stop()
        cls.server.shutdown()
        cls.server.server_close()
        cls.thread.join()

    def setUp(self):
        self.context = self.browser.new_context(viewport={"width": 390, "height": 844})
        self.addCleanup(self.context.close)
        self.requests = []
        self.page = self.context.new_page()
        self.page.on("request", lambda req: self.requests.append((req.method, req.url)))
        self.context.route("**/*", lambda route: route.continue_() if route.request.url.startswith(self.origin + "/") else route.abort())

    def goto(self, path):
        self.page.goto(self.origin + "/" + path, wait_until="domcontentloaded")

    def choose(self, text):
        self.page.get_by_role("button", name=text, exact=True).click()

    def guide(self):
        self.goto("expose-guide.html")
        expect(self.page.locator("#options button")).to_have_count(6)

    def assert_no_overflow(self):
        self.assertTrue(self.page.evaluate("document.documentElement.scrollWidth <= window.innerWidth + 1"))

    def test_mobile_and_enlarged_text(self):
        self.guide()
        for width in (320, 390, 768, 1280):
            self.page.set_viewport_size({"width": width, "height": 840})
            self.assert_no_overflow()
            for button in self.page.locator("#options button").all():
                self.assertGreaterEqual(button.bounding_box()["height"], 48)
        self.page.set_viewport_size({"width": 320, "height": 840})
        self.page.evaluate("document.body.style.fontSize='34px'")
        self.assert_no_overflow()
        self.choose("对方说退钱，可我没弄明白退了多少。")
        self.assert_no_overflow()
        self.choose("我不知道，先告诉我需要核对什么。")
        self.assert_no_overflow()

    def test_keyboard_and_return(self):
        self.guide()
        # Navigate using native keyboard, not a pointer.
        self.page.keyboard.press("Tab")
        self.page.keyboard.press("Tab")
        expect(self.page.locator("#options button").first).to_be_focused()
        self.page.keyboard.press("Enter")
        expect(self.page.locator("#question")).to_be_focused()
        expect(self.page.locator("#steps li")).to_have_count(3)
        self.page.keyboard.press("Tab")
        expect(self.page.locator("#demo")).to_be_focused()
        self.page.keyboard.press("Tab")
        expect(self.page.locator("#back")).to_be_focused()
        self.page.keyboard.press("Enter")
        expect(self.page.locator("#question")).to_be_focused()
        expect(self.page.locator("#options button")).to_have_count(6)
        expect(self.page.locator("#result")).to_be_hidden()

    def test_unknown_and_document_no_forced_amount(self):
        self.guide()
        self.choose("对方说退钱，可我没弄明白退了多少。")
        self.choose("我不知道，先告诉我需要核对什么。")
        expect(self.page.locator("#demo")).to_be_hidden()
        expect(self.page.locator("#question")).to_contain_text("先不计算金额")
        self.choose("重新开始")
        self.choose("我已经收到处理文书，不知道下一步怎么办。")
        expect(self.page.locator("#question")).to_contain_text("期限")
        expect(self.page.locator("#demo")).to_be_hidden()
        expect(self.page.locator("#status")).to_contain_text("优先")

    def test_actual_wasm_handoff_and_reset(self):
        self.guide()
        self.choose("对方说退钱，可我没弄明白退了多少。")
        self.choose("有办结记录，只收到部分退款。")
        self.page.locator("#demo").click()
        expect(self.page.locator("#result")).to_be_visible(timeout=12000)
        expect(self.page.locator("#facts")).to_contain_text("3000.00元")
        expect(self.page.locator("#facts")).to_contain_text("12000.00元")
        expect(self.page.locator("#result-heading")).to_be_focused()
        expect(self.page.locator("#other-facts")).to_be_hidden()
        self.page.locator("#more summary").click()
        expect(self.page.locator("#other-facts")).to_contain_text("17000.00元")
        self.page.set_viewport_size({"width":320,"height":800})
        self.assert_no_overflow()
        self.page.evaluate("document.body.style.fontSize='34px'")
        self.assert_no_overflow()
        self.choose("清除本次演示")
        expect(self.page.locator("#result")).to_be_hidden()
        expect(self.page.locator("#choices button").first).to_be_focused()
        self.assertEqual(urlsplit(self.page.url).fragment, "")
        self.page.reload(wait_until="domcontentloaded")
        expect(self.page.locator("#engine")).to_contain_text("已加载", timeout=12000)
        expect(self.page.locator("#result")).to_be_hidden()

    def test_unverified_result_and_unknown_url(self):
        self.goto("expose-demo.html#not-a-scenario")
        expect(self.page.locator("#engine")).to_contain_text("已加载", timeout=12000)
        expect(self.page.locator("#result")).to_be_hidden()
        self.choose("说退了钱，却没有可靠到账记录")
        expect(self.page.locator("#facts")).to_contain_text("待核实（不是零）")
        expect(self.page.locator("#progress")).to_contain_text("待核实")
        self.assertEqual(urlsplit(self.page.url).fragment, "")

    def test_loading_failure_keeps_guidance(self):
        self.page.route("**/pkg/lre_wasm.js", lambda route: route.abort())
        self.goto("expose-demo.html#partial_refund")
        expect(self.page.locator("#engine")).to_contain_text("暂不能计算", timeout=12000)
        expect(self.page.locator("#result")).to_be_hidden()
        expect(self.page.locator("#choices button").first).to_be_disabled()
        expect(self.page.get_by_role("link",name="不知道选哪个？试试虚构对话")).to_be_visible()

    def test_engine_timeout_does_not_fabricate(self):
        # Deliberately replace the loader ONLY in this fault-injection test.
        self.page.route("**/pkg/lre_wasm.js", lambda route: route.fulfill(
            content_type="text/javascript", body="export default ()=>new Promise(()=>{});"))
        self.goto("expose-demo.html#partial_refund")
        expect(self.page.locator("#engine")).to_contain_text("暂不能计算", timeout=12000)
        expect(self.page.locator("#result")).to_be_hidden()
        expect(self.page.locator("#status")).to_have_text("没有生成计算结果。")
        expect(self.page.locator("#reset")).to_be_disabled()

    def test_no_script_fallback(self):
        with self.browser.new_context(java_script_enabled=False) as context:
            page = context.new_page()
            page.goto(self.origin + "/expose-guide.html")
            expect(page.locator("noscript")).to_be_visible()
            page.goto(self.origin + "/expose-demo.html")
            expect(page.locator("noscript")).to_be_visible()
            expect(page.locator("#choices button").first).to_be_disabled()

    def test_same_origin_get_only_and_no_storage(self):
        self.guide()
        self.choose("找工作时，对方让我先交钱。")
        self.page.locator("#demo").click()
        expect(self.page.locator("#result")).to_be_visible(timeout=12000)
        self.assertTrue(self.requests)
        self.assertTrue(all(method=="GET" and url.startswith(self.origin+"/") for method,url in self.requests))
        self.assertEqual(self.page.evaluate("[localStorage.length,sessionStorage.length]"), [0,0])
        self.assertEqual(self.context.cookies(), [])
        expect(self.page.locator("input,textarea,form")).to_have_count(0)

    def test_worker_journey_three_states_and_clear(self):
        self.goto("worker-journey.html")
        expect(self.page.locator("#received")).to_have_text("3,000 元", timeout=12000)
        expect(self.page.locator("#remaining")).to_have_text("9,000 元")
        expect(self.page.locator("#target-note")).to_contain_text("不是系统估算")
        expect(self.page.locator("#action")).to_contain_text("9,000元")
        self.assertFalse(self.page.locator("#details").evaluate("(el) => el.open"))
        self.page.locator("#next").click()
        expect(self.page.locator("#received")).to_have_text("3,000 元")
        expect(self.page.locator("#remaining")).to_have_text("待核实")
        expect(self.page.locator("#receipt-note")).to_contain_text("不是0元")
        expect(self.page.locator("#heading")).to_be_focused()
        self.page.locator("#details summary").click()
        expect(self.page.locator("#unreturned")).to_have_text("待核实")
        self.page.locator("#next").click()
        expect(self.page.locator("#received")).to_have_text("12,000 元")
        expect(self.page.locator("#remaining")).to_have_text("0 元")
        expect(self.page.locator("#receipt-note")).to_contain_text("20,000元")
        expect(self.page.locator("#receipt-note")).to_contain_text("8,000元")
        expect(self.page.locator("#next")).to_be_hidden()
        self.page.locator("#details summary").click()
        expect(self.page.locator("#unreturned")).to_have_text("8,000 元")
        self.page.locator("#back").click()
        expect(self.page.locator("#remaining")).to_have_text("待核实")
        self.page.locator("#reset").click()
        expect(self.page.locator("#result")).to_be_hidden()
        expect(self.page.locator("#received")).to_have_text("")
        expect(self.page.locator("#begin")).to_be_focused()
        self.page.locator("#begin").click()
        expect(self.page.locator("#received")).to_have_text("3,000 元")
        self.assertTrue(all(method=="GET" and url.startswith(self.origin+"/") for method,url in self.requests))
        self.assertEqual(self.page.evaluate("[localStorage.length,sessionStorage.length]"),[0,0])
        expect(self.page.locator("input,textarea,form")).to_have_count(0)

    def test_worker_journey_narrow_and_large_text_keyboard(self):
        self.goto("worker-journey.html")
        expect(self.page.locator("#received")).to_have_text("3,000 元", timeout=12000)
        self.page.set_viewport_size({"width":320,"height":840})
        self.page.evaluate("document.body.style.fontSize='34px'")
        self.assert_no_overflow()
        self.assertGreaterEqual(self.page.locator("#next").bounding_box()["height"],48)
        self.page.locator("#next").focus()
        self.page.keyboard.press("Enter")
        expect(self.page.locator("#heading")).to_be_focused()
        expect(self.page.locator("#remaining")).to_have_text("待核实")
        self.assert_no_overflow()

    def test_worker_journey_failure_no_amount(self):
        self.page.route("**/pkg/lre_wasm.js", lambda route: route.abort())
        self.goto("worker-journey.html")
        expect(self.page.locator("#status")).to_contain_text("暂不能显示金额",timeout=12000)
        expect(self.page.locator("#result")).to_be_hidden()
        expect(self.page.locator("#received")).to_have_text("")
        expect(self.page.locator("#help")).to_be_visible()

if __name__ == "__main__":
    unittest.main(verbosity=2)
