"""Connects an existing point of sale to KOY using only the Python standard library.

KOY_API_URL=http://localhost:8080/v1 KOY_API_KEY=koysk_... python3 koy_pos.py TICKET-88 15000
"""
import json, os, sys, time, urllib.error, urllib.request

API, KEY = os.environ["KOY_API_URL"], os.environ["KOY_API_KEY"]


def call(method, path, body=None, idempotency_key=None):
    headers = {"Authorization": f"Bearer {KEY}", "Content-Type": "application/json"}
    if idempotency_key:
        headers["Idempotency-Key"] = idempotency_key
    for attempt in range(4):
        req = urllib.request.Request(API + path, json.dumps(body).encode() if body else None, headers, method=method)
        try:
            with urllib.request.urlopen(req, timeout=20) as res:
                return json.load(res)
        except urllib.error.HTTPError as e:
            if e.code < 500 and e.code != 429:
                raise SystemExit(f"KOY {e.code}: {e.read().decode()}")
        except (urllib.error.URLError, TimeoutError):
            pass  # safe to repeat: same idempotency key
        time.sleep(2**attempt)
    raise SystemExit("Sin respuesta. Repite con el mismo ticket; no se duplica el cobro.")


def charge(ticket, centavos, seconds=600):
    p = call("POST", "/payments", {"amountCentavos": centavos, "concept": ticket, "reference": ticket}, f"pos-{ticket}")
    print("QR:", p["qrString"], flush=True)
    end = time.time() + seconds
    while p["status"] in ("CREATED", "PENDING") and time.time() < end:
        time.sleep(2)
        p = call("GET", f"/payments/{p['id']}")
    return p


if __name__ == "__main__":
    result = charge(sys.argv[1], int(sys.argv[2]))
    print(result["status"], "(DEMO, sin dinero)" if result["mode"] == "demo" else "")
    sys.exit(0 if result["status"] == "PAID" else 1)
