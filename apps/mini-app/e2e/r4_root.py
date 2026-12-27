"""Run community_analytics.py and migration_group.py independently against dist."""
import os
from pathlib import Path
from shutil import which

browser_path = os.getenv("FT_BROWSER") or which("chromium")
viewport = dict(width=int(os.getenv("R4_WIDTH", "390")), height=844)

def capture(page, number):
    if not os.getenv("R4_OUT"):
        return
    folder = Path(os.environ["R4_OUT"])
    folder.mkdir(exist_ok=True, parents=True)
    page.evaluate("window.scrollTo(0, 0)")
    page.evaluate("document.fonts.ready")
    page.screenshot(path=folder / f"{number}.png", animations="disabled")
    page.screenshot(path=folder / f"{number}-full.png", full_page=True, animations="disabled")
