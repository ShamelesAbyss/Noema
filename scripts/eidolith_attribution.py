"""Distribution attribution for the EIDOLITH v0.3.0 dependency."""

import hashlib
from pathlib import Path


LICENSE_PATH = "third-party/eidolith/LICENSE"
ATTRIBUTION_PATH = "third-party/eidolith/ATTRIBUTION.md"
LICENSE_SHA256 = "cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30"


def attribution_files():
    root = Path(__file__).resolve().parent.parent
    files = {name: (root / name).read_bytes() for name in (LICENSE_PATH, ATTRIBUTION_PATH)}
    if hashlib.sha256(files[LICENSE_PATH]).hexdigest() != LICENSE_SHA256:
        raise ValueError("EIDOLITH's distributed license differs from pinned upstream source")
    if not files[ATTRIBUTION_PATH].strip():
        raise ValueError("EIDOLITH distribution attribution is missing")
    return files
