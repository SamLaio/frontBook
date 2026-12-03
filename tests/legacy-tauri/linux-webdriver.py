"""在已建置的 Linux Tauri／WebKitGTK 上驗收，不使用瀏覽器替身。"""
import base64
import json
import os
import signal
from pathlib import Path
import subprocess
import tempfile
import time
import urllib.request

ROOT = Path(__file__).resolve().parents[1]
RESULTS = ROOT / 'test-results'
RESULTS.mkdir(exist_ok=True)
env = {**os.environ, 'TAURI_AUTOMATION': 'true', 'GDK_BACKEND': 'x11',
       'FRONTBOOK_TEST_DATA_DIR': tempfile.mkdtemp(prefix='frontbook-linux-')}
application = os.environ.get('FRONTBOOK_LINUX_EXE', str(ROOT / 'src-tauri/target/debug/frontbook'))
driver = subprocess.Popen(['xvfb-run', '-a', str(Path.home() / '.cargo/bin/tauri-driver'),
                           '--port', '4444'], env=env,
                          start_new_session=True,
                          stdout=open(RESULTS / 'linux-driver.log', 'w'), stderr=subprocess.STDOUT)
session = None


def request(method, path, body=None):
    payload = None if body is None else json.dumps(body).encode()
    req = urllib.request.Request('http://127.0.0.1:4444' + path, data=payload, method=method,
                                 headers={'Content-Type': 'application/json'})
    with urllib.request.urlopen(req, timeout=60) as response:
        result = json.load(response)['value']
    if isinstance(result, dict) and 'error' in result:
        raise RuntimeError(result)
    return result


def execute(script, args=None):
    return request('POST', f'/session/{session}/execute/sync', {'script': script, 'args': args or []})


def element(selector):
    return request('POST', f'/session/{session}/element', {'using': 'css selector', 'value': selector})['element-6066-11e4-a52e-4f735466cecf']


def click(selector):
    request('POST', f'/session/{session}/element/{element(selector)}/click', {})


def keys(selector, text):
    request('POST', f'/session/{session}/element/{element(selector)}/value', {'text': text})


try:
    for attempt in range(100):
        try:
            request('GET', '/status')
            break
        except Exception:
            time.sleep(.1)
    created = request('POST', '/session', {'capabilities': {'alwaysMatch': {
        'tauri:options': {'application': application}}}})
    session = created['sessionId']
    for attempt in range(100):
        if execute("return !!document.querySelector('.ProseMirror')"):
            break
        time.sleep(.1)
    keys('#title', '\ue009a')
    keys('#title', 'Linux 中文驗收')
    keys('#author', '測試作者')
    click('.ProseMirror')
    keys('.ProseMirror', '\ue009\ue010')
    keys('.ProseMirror', '中文')
    # WebKitWebDriver 的鍵盤介面會略過非 BMP 字元，另經應用程式貼上入口驗證。
    execute("const d=new DataTransfer();d.setData('text/plain','𠮷😀');document.querySelector('.ProseMirror').dispatchEvent(new ClipboardEvent('paste',{clipboardData:d,bubbles:true,cancelable:true}));")
    text = execute("return document.querySelector('.ProseMirror').textContent")
    assert '中文𠮷😀' in text, text
    click('#vertical')
    assert execute("return getComputedStyle(document.querySelector('.ProseMirror')).writingMode") == 'vertical-rl'
    click('#undo')
    click('#redo')
    keys('#annotation', '\ue009a')
    keys('#annotation', 'ㄓㄨㄥ ㄨㄣˊ')
    execute("document.querySelector('.ProseMirror').focus(); const p=document.querySelector('.ProseMirror p'); const r=document.createRange();r.setStart(p.firstChild,0);r.setEnd(p.firstChild,2);const s=getSelection();s.removeAllRanges();s.addRange(r);")
    time.sleep(.2)
    click('#add-ruby')
    assert execute("return document.querySelectorAll('.ProseMirror ruby').length") == 1
    click('#undo')
    assert execute("return document.querySelectorAll('.ProseMirror ruby').length") == 0
    click('#redo')
    click('#preview')
    for attempt in range(100):
        if execute("return !document.querySelector('#preview-frame').hidden"):
            break
        time.sleep(.1)
    click('#code')
    code = execute("return document.querySelector('#source-code').textContent")
    assert '<ruby>' in code and '中文' in code, code
    screenshot = request('GET', f'/session/{session}/screenshot')
    (RESULTS / 'linux-webkitgtk.png').write_bytes(base64.b64decode(screenshot))
    time.sleep(1)
    recovery = Path(env['FRONTBOOK_TEST_DATA_DIR']) / 'recovery.frontbook'
    book = json.loads(recovery.read_text())
    assert book['metadata']['title'] == 'Linux 中文驗收'
    assert book['vertical']
    (RESULTS / 'linux-webkitgtk.json').write_text(json.dumps({
        'application': application, 'capabilities': created.get('capabilities'),
        'checks': ['中文及罕用字', '直排', '復原重做', 'Ruby', 'Rust預覽', 'XHTML', '原生復原存檔']}, ensure_ascii=False, indent=2))
    print('Linux 原生 WebKitGTK：中文／直排／Ruby／復原／Rust 預覽／復原存檔通過。')
finally:
    if session:
        (RESULTS / 'linux-final.png').write_bytes(base64.b64decode(request('GET', f'/session/{session}/screenshot')))
        print(execute("return {active:document.activeElement.outerHTML.slice(0,200),text:document.querySelector('.ProseMirror').textContent,title:document.querySelector('#title').value,message:document.querySelector('#message').textContent}"))
        request('DELETE', f'/session/{session}')
    os.killpg(driver.pid, signal.SIGTERM)
    driver.wait(timeout=10)
