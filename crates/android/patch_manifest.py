#!/usr/bin/env python3
"""Adds the shared fonts to the generated Android manifest (see IngUnFonts.kt).

IngUn Office declares the provider that lends its fonts; Kean, Kid and Kui declare
that they look for it, which Android 11 and later require before they can see it.
Usage: patch_manifest.py AndroidManifest.xml <kean|kid|kui|office>
"""
import sys

AUTHORITY = "com.ingunsofttech.office.fonts"
path, app = sys.argv[1], sys.argv[2]
text = open(path, encoding="utf-8").read()
if AUTHORITY in text:
    sys.exit(0)
if app == "office":
    entry = (f'        <provider android:name=".IngUnFontProvider" android:authorities="{AUTHORITY}"\n'
             f'            android:exported="true" />\n')
    assert text.count("</application>") == 1, "expected one <application>"
    text = text.replace("</application>", entry + "    </application>")
else:
    entry = f'    <queries>\n        <provider android:authorities="{AUTHORITY}" />\n    </queries>\n'
    i = text.find("<application")
    assert i > 0, "expected <application>"
    text = text[:i] + entry.lstrip(" ") + "    " + text[i:]
open(path, "w", encoding="utf-8").write(text)
print(f"{path}: shared fonts added for {app}")
