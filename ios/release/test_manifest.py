import plistlib
import subprocess
import tempfile
from pathlib import Path

source = Path("ios/Roadwright/PrivacyInfo.xcprivacy")
with tempfile.TemporaryDirectory() as directory:
    manifest = Path(directory) / source.name
    for data, expected in [(plistlib.loads(source.read_bytes()), 0), ({}, 1)]:
        manifest.write_bytes(plistlib.dumps(data, fmt=plistlib.FMT_BINARY))
        result = subprocess.run(["bash", "ios/release/check-manifest.sh", manifest])
        if result.returncode != expected:
            raise SystemExit("Incorrect privacy manifest check")
