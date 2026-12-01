# The terminal is the source of truth: neutrals come from foot.ini's
# background/foreground and accents from regular1-regular6. The home page is
# rendered into the cache with the same palette so its URL stays clean.

import os
from pathlib import Path

config.load_autoconfig(True)

CONFIG_DIR = os.path.dirname(os.path.abspath(__file__))


def _hex(value, fallback):
    """Return a #rrggbb color from a foot.ini value."""
    if not value:
        return fallback
    value = value.split()[0].lstrip("#")
    if value.startswith("0x"):
        value = value[2:]
    if len(value) == 8:
        value = value[:6]
    if len(value) == 6:
        try:
            int(value, 16)
        except ValueError:
            return fallback
        return "#" + value.lower()
    return fallback


def _foot_path():
    config_home = os.environ.get("XDG_CONFIG_HOME") or os.path.expanduser("~/.config")
    return os.path.join(config_home, "foot", "foot.ini")


def _read_foot_colors():
    """Read the dark color section of foot.ini, if it exists."""
    sections = {}
    section = None
    try:
        with open(_foot_path(), encoding="utf-8") as file:
            for line in file:
                line = line.strip()
                if not line or line.startswith("#"):
                    continue
                if line.startswith("[") and line.endswith("]"):
                    section = line[1:-1].strip()
                    sections.setdefault(section, {})
                elif section is not None and "=" in line:
                    key, value = line.split("=", 1)
                    sections[section][key.strip()] = value.strip()
    except OSError:
        pass
    return sections.get("colors-dark") or sections.get("colors") or {}


def _read_foot_fonts():
    """Read the [main] font lines from foot.ini."""
    fonts = []
    section = None
    try:
        with open(_foot_path(), encoding="utf-8") as file:
            for line in file:
                line = line.strip()
                if not line or line.startswith("#"):
                    continue
                if line.startswith("[") and line.endswith("]"):
                    section = line[1:-1].strip()
                elif section == "main" and "=" in line:
                    key, value = line.split("=", 1)
                    if key.strip() == "font":
                        fonts.append(value.strip())
    except OSError:
        pass
    return fonts


def _number(value, fallback):
    if not value:
        return fallback
    value = value.strip().lower()
    for suffix in ("pt", "px"):
        if value.endswith(suffix):
            value = value[:-2]
            break
    try:
        return float(value)
    except ValueError:
        return fallback

_FONT_WEIGHTS = {
    "thin": 100,
    "extralight": 200,
    "ultralight": 200,
    "light": 300,
    "regular": 400,
    "normal": 400,
    "book": 400,
    "medium": 500,
    "demibold": 600,
    "semibold": 600,
    "bold": 700,
    "extrabold": 800,
    "ultrabold": 800,
    "black": 900,
    "heavy": 900,
}


def _font_weight(value, fallback):
    if not value:
        return fallback
    value = value.strip().lower().replace("-", "").replace(" ", "")
    if value.isdigit():
        return max(1, min(1000, int(value)))
    return _FONT_WEIGHTS.get(value, fallback)


def _font_style(value):
    value = (value or "").strip().lower()
    if "italic" in value:
        return "italic"
    if "oblique" in value:
        return "oblique"
    return "normal"


def _parse_font(pattern):
    parts = pattern.split(":")
    family = parts[0].strip().strip("\"'") or "FiraCode Nerd Font"
    attrs = {}
    for part in parts[1:]:
        if "=" in part:
            key, value = part.split("=", 1)
            attrs[key.strip().lower()] = value.strip()
    size = 16.0
    if "size" in attrs:
        size = _number(attrs["size"], size)
    elif "pixelsize" in attrs:
        size = _number(attrs["pixelsize"], 16.0) * 72.0 / 96.0
    weight = _font_weight(attrs.get("weight"), 400)
    if "bold" in (attrs.get("style") or "").lower() or "bold" in (attrs.get("slant") or "").lower():
        weight = max(weight, 700)
    style = _font_style(attrs.get("slant") or attrs.get("style"))
    return family, size, weight, style


def _css_font(families):
    """Return a CSS font-family list, with monospace as the last fallback."""
    css = []
    for family in families:
        if family.lower() in {
            "serif",
            "sans-serif",
            "monospace",
            "cursive",
            "fantasy",
            "system-ui",
        }:
            css.append(family.lower())
        else:
            css.append('"' + family.replace("\\", "\\\\").replace('"', '\\"') + '"')
    if "monospace" not in css:
        css.append("monospace")
    return ", ".join(css)


def _font_families(fonts):
    families = []
    for pattern in fonts:
        name = pattern.split(":", 1)[0].strip().strip("\"'")
        if name and name not in families:
            families.append(name)
    return families

fonts = _read_foot_fonts()
font_families = _font_families(fonts)

if fonts:
    font_family, font_pt, font_weight, font_style = _parse_font(fonts[0])
else:
    font_family, font_pt, font_weight, font_style = "FiraCode Nerd Font", 16.0, 700, "normal"
    font_families = [font_family]

font_px = font_pt * 96.0 / 72.0

# Qt font strings want the style/weight before the size.
qt_style = "" if font_style == "normal" else font_style + " "
qt_weight = "" if font_weight == 400 else f"{font_weight} "


def _rgb(color):
    return tuple(int(color[i:i + 2], 16) for i in (1, 3, 5))


def _mix(a, b, t):
    """Blend two #rrggbb colors, 0.0 for a and 1.0 for b."""
    ar, ag, ab = _rgb(a)
    br, bg, bb = _rgb(b)
    return "#%02x%02x%02x" % (
        round(ar + (br - ar) * t),
        round(ag + (bg - ag) * t),
        round(ab + (bb - ab) * t),
    )

raw = _read_foot_colors()


def _color(name, fallback):
    return _hex(raw.get(name), fallback)

background = _color("background", "#1f1f1f")
foreground = _color("foreground", "#d6d6d6")
red = _color("regular1", "#f38ba8")
green = _color("regular2", "#a6e3a1")
yellow = _color("regular3", "#f9e2af")
blue = _color("regular4", "#89b4fa")
mauve = _color("regular5", "#f5c2e7")
teal = _color("regular6", "#94e2d5")

base00 = background
base01 = _mix(background, "#000000", 0.20)
base02 = _mix(background, foreground, 0.13)
base03 = _mix(background, foreground, 0.32)
base04 = _mix(background, foreground, 0.55)
base05 = foreground
base06 = _mix(foreground, "#ffffff", 0.25)
base07 = _mix(foreground, "#ffffff", 0.50)
base08 = red
base09 = _mix(red, yellow, 0.50)
base0A = yellow
base0B = green
base0C = teal
base0D = blue
base0E = mauve
base0F = _color("bright6", teal)

c.colors.webpage.darkmode.enabled = True
c.colors.webpage.preferred_color_scheme = "dark"
c.colors.webpage.darkmode.policy.images = "never"
c.colors.webpage.bg = base00

home_source = Path(CONFIG_DIR, "home.html")

theme_style = (
    "<style>:root {"
    f" --bg: {base00}; --fg: {base05}; --red: {base08};"
    f" --yellow: {base0A}; --green: {base0B}; --teal: {base0C};"
    f" --blue: {base0D}; --mauve: {base0E};"
    f" --font: {_css_font(font_families)}; --font-size: {font_px:.2f}px;"
    f" --font-weight: {font_weight}; --font-style: {font_style};"
    " }</style>"
)
try:
    cache_dir = Path(
        os.environ.get("XDG_CACHE_HOME") or os.path.expanduser("~/.cache"),
        "qutebrowser",
    )
    cache_dir.mkdir(parents=True, exist_ok=True)
    home_cache = cache_dir / "home.html"
    rendered = home_source.read_text(encoding="utf-8").replace(
        'src="logo.png"',
        f'src="{Path(CONFIG_DIR, "logo.png").as_uri()}"',
    )
    home_cache.write_text(
        rendered.replace("</head>", theme_style + "\n</head>", 1),
        encoding="utf-8",
    )
    home_url = home_cache.as_uri()
except OSError:
    home_url = home_source.as_uri()

c.url.default_page = home_url
c.url.start_pages = [home_url]

c.downloads.location.directory = "~/Downloads"
c.downloads.location.prompt = False
c.downloads.location.remember = True
c.downloads.remove_finished = 1000

c.auto_save.session = True

config.set("fileselect.handler", "external")
config.set(
    "fileselect.single_file.command",
    ["foot", "--app-id", "filechoose_fzf", "sh", "-c", f"{CONFIG_DIR}/fileselect.py File > {{}}"],
)
config.set(
    "fileselect.multiple_files.command",
    ["foot", "--app-id", "filechoose_fzf", "sh", "-c", f"{CONFIG_DIR}/fileselect.py Files --multi > {{}}"],
)
config.set(
    "fileselect.folder.command",
    ["foot", "--app-id", "filechoose_fzf", "sh", "-c", f"{CONFIG_DIR}/fileselect.py Folder --directory > {{}}"],
)

c.statusbar.widgets = ["url", "progress"]

c.scrolling.bar = "never"

c.tabs.favicons.scale = 1.0
c.tabs.position = "top"
c.tabs.width = "3%"

c.window.transparent = False

c.colors.completion.fg = base05
c.colors.completion.odd.bg = base01
c.colors.completion.even.bg = base01
c.colors.completion.category.fg = base05
c.colors.completion.category.bg = base01
c.colors.completion.category.border.top = base01
c.colors.completion.category.border.bottom = base01
c.colors.completion.item.selected.fg = base00
c.colors.completion.item.selected.bg = base0D
c.colors.completion.item.selected.border.top = base0D
c.colors.completion.item.selected.border.bottom = base0D
c.colors.completion.item.selected.match.fg = base00
c.colors.completion.match.fg = base0D
c.colors.completion.scrollbar.fg = base05
c.colors.completion.scrollbar.bg = base01

c.colors.contextmenu.disabled.bg = base01
c.colors.contextmenu.disabled.fg = base04
c.colors.contextmenu.menu.bg = base00
c.colors.contextmenu.menu.fg = base05
c.colors.contextmenu.selected.bg = base02
c.colors.contextmenu.selected.fg = base05

c.colors.downloads.bar.bg = base00
c.colors.downloads.start.fg = base00
c.colors.downloads.start.bg = base0D
c.colors.downloads.stop.fg = base00
c.colors.downloads.stop.bg = base0C
c.colors.downloads.error.fg = base08

c.colors.hints.fg = base00
c.colors.hints.bg = base0A
c.colors.hints.match.fg = base08

c.fonts.hints = f"{qt_style}{qt_weight}{font_pt * 0.625:g}pt {font_family}"

c.hints.padding = {"top": 1, "bottom": 1, "left": 3, "right": 3}
c.hints.border = "1px solid " + base01
c.hints.radius = 4

c.colors.keyhint.fg = base05
c.colors.keyhint.suffix.fg = base05
c.colors.keyhint.bg = base00

c.colors.messages.error.fg = base00
c.colors.messages.error.bg = base08
c.colors.messages.error.border = base08
c.colors.messages.warning.fg = base00
c.colors.messages.warning.bg = base0E
c.colors.messages.warning.border = base0E
c.colors.messages.info.fg = base05
c.colors.messages.info.bg = base00
c.colors.messages.info.border = base00

c.colors.prompts.fg = base05
c.colors.prompts.border = base00
c.colors.prompts.bg = base00
c.colors.prompts.selected.bg = base02
c.colors.prompts.selected.fg = base05

c.colors.statusbar.normal.fg = base0B
c.colors.statusbar.normal.bg = base00
c.colors.statusbar.insert.fg = base00
c.colors.statusbar.insert.bg = base0D
c.colors.statusbar.passthrough.fg = base00
c.colors.statusbar.passthrough.bg = base0C
c.colors.statusbar.private.fg = base05
c.colors.statusbar.private.bg = base01
c.colors.statusbar.command.fg = base05
c.colors.statusbar.command.bg = base00
c.colors.statusbar.command.private.fg = base05
c.colors.statusbar.command.private.bg = base00
c.colors.statusbar.caret.fg = base00
c.colors.statusbar.caret.bg = base0E
c.colors.statusbar.caret.selection.fg = base00
c.colors.statusbar.caret.selection.bg = base0D
c.colors.statusbar.progress.bg = base0D
c.colors.statusbar.url.fg = base05
c.colors.statusbar.url.error.fg = base08
c.colors.statusbar.url.hover.fg = base05
c.colors.statusbar.url.success.http.fg = base0C
c.colors.statusbar.url.success.https.fg = base0B
c.colors.statusbar.url.warn.fg = base0E

c.colors.tabs.bar.bg = base00
c.colors.tabs.indicator.start = base0D
c.colors.tabs.indicator.stop = base0C
c.colors.tabs.indicator.error = base08
c.colors.tabs.odd.fg = base05
c.colors.tabs.odd.bg = base01
c.colors.tabs.even.fg = base05
c.colors.tabs.even.bg = base00
c.colors.tabs.pinned.even.bg = base0C
c.colors.tabs.pinned.even.fg = base07
c.colors.tabs.pinned.odd.bg = base0B
c.colors.tabs.pinned.odd.fg = base07
c.colors.tabs.pinned.selected.even.bg = base02
c.colors.tabs.pinned.selected.even.fg = base05
c.colors.tabs.pinned.selected.odd.bg = base02
c.colors.tabs.pinned.selected.odd.fg = base05
c.colors.tabs.selected.odd.fg = base05
c.colors.tabs.selected.odd.bg = base02
c.colors.tabs.selected.even.fg = base05
c.colors.tabs.selected.even.bg = base02

c.fonts.default_family = font_families
c.fonts.default_size = f"{font_pt:g}pt"

# The terminal's weight and slant apply to qutebrowser's UI fonts too.
qt_font = f"{qt_style}{qt_weight}{font_pt:g}pt {font_family}"
for name in (
    "completion.entry",
    "completion.category",
    "debug_console",
    "downloads",
    "keyhint",
    "messages.error",
    "messages.info",
    "messages.warning",
    "prompts",
    "statusbar",
    "tabs.selected",
    "tabs.unselected",
):
    config.set(f"fonts.{name}", qt_font)

c.fonts.web.family.standard = font_family
c.fonts.web.family.serif = font_family
c.fonts.web.family.sans_serif = font_family
c.fonts.web.family.fixed = font_family
c.fonts.web.family.fantasy = font_family
c.fonts.web.family.cursive = font_family

c.qt.args = [
    "enable-gpu-rasterization",
    "enable-zero-copy",
    "enable-native-gpu-memory-buffers",
    "ignore-gpu-blocklist",
    "enable-accelerated-video-decode",
    "enable-accelerated-mjpeg-decode",
    "enable-accelerated-vpx-decode",
]

c.content.webgl = True
