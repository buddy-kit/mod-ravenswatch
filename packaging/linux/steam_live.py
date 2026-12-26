"""Use an already available Steam UI. Never enable debugging or start a service."""
import asyncio
import json
import re
import subprocess

BASE = "127.0.0.1:8080"


def available():
    result = subprocess.run(["ss", "-H", "-ltnp", "sport", "=", ":8080"],
                            capture_output=True, text=True, timeout=1, check=True)
    return any(line.split()[3:4] == [BASE] and '"steamwebhelper",' in line
               for line in result.stdout.splitlines())


def endpoint(pages):
    for page in pages:
        if (page.get("title") == "SharedJSContext"
                and page.get("url", "").startswith("https://steamloopback.host/")
                and page.get("type") == "page"):
            url = page.get("webSocketDebuggerUrl", "")
            if re.fullmatch(r"ws://127\.0\.0\.1:8080/devtools/page/[a-zA-Z0-9-]+", url):
                return url
    raise ValueError("Steam UI unavailable")


# Changes are scoped to one signed-in account and one game. Only return success
# after Steam reports the requested value, including for idempotent installs.
SCRIPT = """([account, command, remove]) => new Promise(resolve => {
    const game = 2071280;
    const matches = () => location.origin === 'https://steamloopback.host' &&
        window.App?.m_CurrentUser?.strSteamID === account;
    if (!matches()) return resolve(false);
    const apps = SteamClient.Apps;
    const desired = remove ? '' : command;
    let subscription, sent = false, done = false;
    const finish = ok => {
        if (done) return;
        done = true;
        clearTimeout(timer);
        resolve(ok);
        queueMicrotask(() => subscription?.unregister());
    };
    const timer = setTimeout(() => finish(false), 2500);
    subscription = apps.RegisterForAppDetails(game, details => {
        if (done) return;
        if (!matches() || details?.unAppID !== game) return finish(false);
        const current = details.strLaunchOptions;
        if (current === desired) return finish(true);
        if (current !== (remove ? command : '')) return finish(false);
        if (!sent) {
            sent = true;
            apps.SetAppLaunchOptions(game, desired);
        }
    });
})"""


async def apply(account, command, remove):
    import aiohttp

    if not account.isdecimal() or not 0 < int(account) < 2**32:
        return False
    steam_id = str(76561197960265728 + int(account))
    args = json.dumps([steam_id, command, remove])
    async with aiohttp.ClientSession() as session:
        async with session.get(f"http://{BASE}/json/list", allow_redirects=False) as response:
            if response.status != 200:
                return False
            url = endpoint(await response.json(content_type=None))
        async with session.ws_connect(url) as ws:
            await ws.send_json({"id": 1, "method": "Runtime.evaluate", "params": {
                "expression": f"({SCRIPT})({args})", "awaitPromise": True, "returnByValue": True}})
            while True:
                reply = await ws.receive_json()
                if reply.get("id") == 1:
                    return reply.get("result", {}).get("result", {}).get("value") is True


def configure(account, command, remove):
    try:
        if available():
            return asyncio.run(asyncio.wait_for(apply(account, command, remove), 4))
    except Exception:
        # Optional Steam UI and aiohttp versions vary across SteamOS releases.
        return False
    return False
