#!/usr/bin/env python3
"""Adds the shared fonts (IngUnFonts.kt) and, for IngUn Office, updating the other apps
(IngUnUpdate.kt) to the generated Android manifest.

IngUn Office declares the provider that lends its fonts; Kean, Kid and Kui declare
that they look for it, which Android 11 and later require before they can see it.
Usage: patch_manifest.py AndroidManifest.xml <kean|kid|kui|office>
"""
import os
import sys

AUTHORITY = "com.ingunsofttech.office.fonts"
path, app = sys.argv[1], sys.argv[2]
text = open(path, encoding="utf-8").read()
if AUTHORITY in text:
    sys.exit(0)
if app == "office":
    entry = (f'        <provider android:name=".IngUnFontProvider" android:authorities="{AUTHORITY}"\n'
             f'            android:exported="true" />\n'
             # Updates: Android's installer reads the downloaded APK through this provider.
             f'        <provider android:name="androidx.core.content.FileProvider"\n'
             f'            android:authorities="com.ingunsofttech.office.updates"\n'
             f'            android:exported="false" android:grantUriPermissions="true">\n'
             f'            <meta-data android:name="android.support.FILE_PROVIDER_PATHS"\n'
             f'                android:resource="@xml/ingun_update_paths" />\n'
             f'        </provider>\n')
    assert text.count("</application>") == 1, "expected one <application>"
    text = text.replace("</application>", entry + "    </application>")
    # Installing the other apps' updates (Android asks the user each time), and seeing
    # which of them are installed.
    extra = ('    <uses-permission android:name="android.permission.REQUEST_INSTALL_PACKAGES" />\n'
             '    <queries>\n' + ''.join(f'        <package android:name="com.ingunsofttech.{a}" />\n' for a in ("kean", "kid", "kui")) + '    </queries>\n')
    i = text.find("<application")
    text = text[:i] + extra.lstrip(" ") + "    " + text[i:]
    res = os.path.join(os.path.dirname(path), "res", "xml")
    os.makedirs(res, exist_ok=True)
    with open(os.path.join(res, "ingun_update_paths.xml"), "w", encoding="utf-8") as f:
        f.write('<?xml version="1.0" encoding="utf-8"?>\n<paths>\n    <cache-path name="updates" path="updates/" />\n</paths>\n')
else:
    entry = f'    <queries>\n        <provider android:authorities="{AUTHORITY}" />\n    </queries>\n'
    i = text.find("<application")
    assert i > 0, "expected <application>"
    text = text[:i] + entry.lstrip(" ") + "    " + text[i:]
open(path, "w", encoding="utf-8").write(text)
print(f"{path}: shared fonts added for {app}")
