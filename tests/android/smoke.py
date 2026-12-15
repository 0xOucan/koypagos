#!/usr/bin/env python3
"""Drives the installed APK through adb, the way a person would: taps on visible labels.

Usage: KOY_WIPE_DEVICE=yes python3 tests/android/smoke.py   (a test emulator or phone: clears the app's data)
"""
import os, re, subprocess, sys, time
import xml.etree.ElementTree as ET

PKG = "mx.koy.app"


def adb(*a, binary=False):
    r = subprocess.run(["adb", *a], capture_output=True, check=True, timeout=120).stdout
    return r if binary else r.decode(errors="replace")


def nodes():
    for _ in range(5):
        try:
            adb("shell", "uiautomator", "dump", "/data/local/tmp/ui.xml")
            return list(ET.fromstring(adb("exec-out", "cat", "/data/local/tmp/ui.xml")).iter("node"))
        except (ET.ParseError, subprocess.CalledProcessError):
            time.sleep(1)
    sys.exit("uiautomator does not answer")


def find(pattern, cls="", timeout=20):
    end = time.time() + timeout
    while time.time() < end:
        for n in nodes():
            label = " ".join(filter(None, (n.get("text"), n.get("content-desc"), n.get("hint"))))
            x1, y1, x2, y2 = map(int, re.findall(r"-?\d+", n.get("bounds")))
            if re.search(pattern, label) and cls in n.get("class", "") and x2 > x1 and y2 > y1:
                return n, (x1 + x2) // 2, (y1 + y2) // 2
        time.sleep(0.5)
    shot("failure")
    sys.exit(f"not on screen: {pattern}")


def tap(pattern, cls=""):
    _, x, y = find(pattern, cls)
    adb("shell", "input", "tap", str(x), str(y))
    time.sleep(0.8)


def scroll_to(pattern):
    """Brings a row clear of the fixed bottom menu."""
    limit = find("^Inicio$")[2] - 150
    for _ in range(14):
        hits = [n for n in nodes() if re.search(pattern, n.get("text") or "")]
        if hits:
            _, y1, _, y2 = map(int, re.findall(r"-?\d+", hits[0].get("bounds")))
            if y2 - y1 > 50 and y2 < limit:
                return
        adb("shell", "input", "swipe", "500", "1500", "500", "1000", "300")
        time.sleep(0.8)
    shot("failure")
    sys.exit(f"cannot scroll to: {pattern}")


def fill(index, value):
    field = [n for n in nodes() if n.get("class") == "android.widget.EditText"][index]
    x1, y1, x2, y2 = map(int, re.findall(r"-?\d+", field.get("bounds")))
    adb("shell", "input", "tap", str((x1 + x2) // 2), str((y1 + y2) // 2))
    time.sleep(0.8)
    adb("shell", "input", "text", value.replace(" ", "%s"))
    time.sleep(0.8)


def shot(name):
    folder = sys.argv[1] if len(sys.argv) > 1 else "/tmp"
    with open(f"{folder}/and-{name}.png", "wb") as f:
        f.write(adb("exec-out", "screencap", "-p", binary=True))


def restart():
    adb("shell", "am", "force-stop", PKG)
    adb("shell", "am", "start", "-W", "-n", f"{PKG}/.MainActivity")


def backup_key():
    tap("^Más$")
    scroll_to("^Ajustes")
    tap("^Ajustes")
    scroll_to("Ver clave de respaldo")
    tap("Ver clave de respaldo")
    return find(r"^[0-9a-f]{4}( [0-9a-f]{4}){15}$")[0].get("text")


if __name__ == "__main__":
    # It wipes the app's data and turns on airplane mode: only on a test device, and only on purpose.
    if os.environ.get("KOY_WIPE_DEVICE") != "yes":
        sys.exit("Clears the app's data. Run with KOY_WIPE_DEVICE=yes on a test device only")
    adb("shell", "settings", "put", "secure", "show_ime_with_hard_keyboard", "0")
    adb("shell", "cmd", "connectivity", "airplane-mode", "enable")
    adb("shell", "pm", "clear", PKG)
    restart()
    find("Hola")
    shot("home")
    print("ok  starts without an account", flush=True)

    tap("^Más$")
    tap("^Mis productos")
    tap("^Agregar$", "Button")
    find("Nombre")
    fill(0, "Refresco")
    fill(1, "18.50")
    fill(2, "10")
    shot("product")
    tap("^Guardar$")
    find("Refresco")
    restart()
    tap("^Vender")
    find("Sin internet")
    tap("Refresco.*18.50")
    tap(r"^Cobrar \$18.50", "Button")
    tap("^Efectivo")
    tap("50.00", "Button")
    shot("change")
    tap("^Terminar venta")
    find("31.50")
    shot("done")
    tap("^Nueva venta")
    restart()
    tap("^Vender")
    find("Quedan 9 pza")
    print("ok  cash sale in airplane mode survives a restart (SQLite)", flush=True)

    tap("^Regresar")
    key = backup_key()
    adb("shell", "input", "keyevent", "4")
    time.sleep(1)
    find("Ver clave de respaldo")
    print("ok  Back closes a sheet, not the app", flush=True)
    restart()
    assert backup_key() == key, "the account changed after a restart"
    print("ok  account key survives a restart (Android Keystore)", flush=True)
    adb("shell", "cmd", "connectivity", "airplane-mode", "disable")
