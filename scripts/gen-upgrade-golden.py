#!/usr/bin/env python3
"""Writes android/<app>/src/test/resources/upgrade/<app>.json from the GPUI side (E8.4).

Sources read, per app:
  apps/<app>/gpuiforge.json                                   application id
  apps/<app>/platforms/android/app/src/main/AndroidManifest.xml   component FQCNs, exported flags, authorities
  crates/rosty_android/kotlin/dev/rosty/bridge/*.kt           SharedPreferences names, NotificationChannel ids
  apps/<app>/platforms/android/{app,host}/src/main/**/*.kt    the same, for the ejected GPUI host

The result is committed and NEVER regenerated once the GPUI sources are gone (E8.6): the Kotlin
UpgradeIdentityTest compares the new app with it. Hand-written keys ("renamed", "dropped*", "dataFiles", "roleComponents")
are kept when the file already exists. Run: python3 scripts/gen-upgrade-golden.py [app ...]
"""
import json, re, sys, xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ANDROID_NS = "{http://schemas.android.com/apk/res/android}"
BRIDGE = ROOT / "crates/rosty_android/kotlin/dev/rosty/bridge"
IMPORTANCE = {"IMPORTANCE_LOW": 2, "IMPORTANCE_DEFAULT": 3, "IMPORTANCE_HIGH": 4}
# Which GPUI bridge files each app's process loaded (the bridge is shared source, every app compiled the whole dir; these
# are the ones whose prefs and channels the app actually used).
BRIDGE_FILES = {
    "phone": ["RostyBridge", "SettingsMirror", "CallReminders", "WaIncoming"],
    "messages": ["RostyBridge", "ScheduledSms", "MessageNotifications", "MessageReminders"],
    "contacts": ["RostyBridge", "BirthdayReminders"],
    "stops": ["RostyBridge", "TripService", "TripAlarm", "AlarmSound"],
}


def consts(text):
    return dict(re.findall(r'const val (\w+)\s*=\s*"([^"]*)"', text))


def resolve(token, table):
    token = token.strip()
    return token.strip('"') if token.startswith('"') else table.get(token)


def scan(path):
    text = path.read_text()
    table = consts(text)
    prefs, channels = set(), {}
    for m in re.finditer(r"getSharedPreferences\(\s*(\"[^\"]+\"|\w+)", text):
        if (v := resolve(m.group(1), table)):
            prefs.add(v)
    for m in re.finditer(
        r"NotificationChannel\(\s*(\"[^\"]+\"|\w+),\s*\"[^\"]*\",\s*NotificationManager\.(IMPORTANCE_\w+)", text
    ):
        if (v := resolve(m.group(1), table)):
            channels[v] = IMPORTANCE[m.group(2)]
    return prefs, channels


def components(app, app_id):
    manifest = ROOT / f"apps/{app}/platforms/android/app/src/main/AndroidManifest.xml"
    application = ET.parse(manifest).getroot().find("application")
    out = []
    for e in application:
        if e.tag not in ("activity", "activity-alias", "service", "receiver", "provider"):
            continue
        name = e.get(ANDROID_NS + "name")
        fq = app_id + name if name.startswith(".") else name
        item = {"kind": e.tag, "name": fq, "exported": e.get(ANDROID_NS + "exported") == "true"}
        auth = e.get(ANDROID_NS + "authorities")
        if auth:
            item["authorities"] = auth.replace("${applicationId}", app_id)
        out.append(item)
    return out


def main(apps):
    for app in apps:
        forge = json.loads((ROOT / f"apps/{app}/gpuiforge.json").read_text())
        app_id = forge["platforms"]["android"]["application-id"]
        prefs, channels = set(), {}
        files = [BRIDGE / f"{n}.kt" for n in BRIDGE_FILES[app]]
        files += sorted((ROOT / f"apps/{app}/platforms/android").glob("*/src/main/**/*.kt"))
        for f in files:
            p, c = scan(f)
            prefs |= p
            channels |= c
        target = ROOT / f"android/{app}/src/test/resources/upgrade/{app}.json"
        old = json.loads(target.read_text()) if target.exists() else {}
        golden = {
            "app": app,
            "applicationId": app_id,
            "components": components(app, app_id),
            "prefs": sorted(prefs),
            "channels": [{"id": k, "importance": v} for k, v in sorted(channels.items())],
        }
        for key in ("renamed", "droppedPrefs", "droppedChannels", "droppedComponents", "dataFiles", "roleComponents", "providers"):
            if key in old:
                golden[key] = old[key]
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(json.dumps(golden, indent=2) + "\n")
        print("wrote", target.relative_to(ROOT))


main(sys.argv[1:] or sorted(BRIDGE_FILES))
