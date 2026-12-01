-- Palette derived from the terminal config (foot.ini).
--
-- background/foreground drive the neutral shades, ANSI regular1-regular6 drive
-- the accents, and the cursor foreground becomes the "peach" accent. Edit
-- ~/.config/foot/foot.ini and restart nvim to update the colors.

local function parse_hex(value)
  if not value then
    return nil
  end
  value = value:gsub("^%s+", ""):gsub("%s+$", "")
  value = value:gsub("^#", ""):gsub("^0x", "")
  local n = tonumber(value, 16)
  if not n then
    return nil
  end
  if #value == 6 then
    return n
  elseif #value == 8 then
    -- foot uses #RRGGBBAA; drop alpha for Neovim.
    return math.floor(n / 256)
  end
  return nil
end

local function mix(a, b, t)
  local ar, ag, ab = math.floor(a / 65536) % 256, math.floor(a / 256) % 256, a % 256
  local br, bg, bb = math.floor(b / 65536) % 256, math.floor(b / 256) % 256, b % 256
  local r = math.floor(ar + (br - ar) * t + 0.5)
  local g = math.floor(ag + (bg - ag) * t + 0.5)
  local bl = math.floor(ab + (bb - ab) * t + 0.5)
  return r * 65536 + g * 256 + bl
end

local function read_raw()
  local dir = vim.env.XDG_CONFIG_HOME
  if not dir or dir == "" then
    dir = (vim.env.HOME or "") .. "/.config"
  end
  local file = io.open(dir .. "/foot/foot.ini", "r")
  if not file then
    return {}
  end
  local raw = {}
  local in_colors = false
  for line in file:lines() do
    line = line:gsub("^%s+", ""):gsub("%s+$", "")
    if line:sub(1, 1) == "[" then
      local section = line:match("^%[([^%]]+)%]") or ""
      in_colors = section == "colors" or section == "colors-dark" or section == "colors-light"
    elseif in_colors and line ~= "" and not line:match("^#") then
      local key, value = line:match("^([^=]+)=(.*)$")
      if key then
        raw[key:gsub("%s+$", "")] = value
      end
    end
  end
  file:close()
  return raw
end

local function get(raw, key)
  local value = raw[key]
  if not value then
    return nil
  end
  return parse_hex(value:match("^%s*(%S+)"))
end

local function cursor_fg(raw)
  local value = raw.cursor
  if not value then
    return nil
  end
  local _, second = value:match("^%s*(%S+)%s+(%S+)")
  return parse_hex(second)
end

local function palette()
  local raw = read_raw()
  local base = get(raw, "background") or 0x1f1f1f
  local text = get(raw, "foreground") or 0xd6d6d6
  local crust = mix(base, 0x000000, 0.42)
  return {
    base = base,
    text = text,
    crust = crust,
    mantle = mix(base, crust, 0.5),
    surface0 = mix(base, text, 0.11),
    surface1 = mix(base, text, 0.225),
    surface2 = mix(base, text, 0.33),
    overlay0 = mix(base, text, 0.45),
    overlay1 = mix(base, text, 0.55),
    overlay2 = mix(base, text, 0.65),
    subtext0 = mix(base, text, 0.80),
    subtext1 = mix(base, text, 0.90),
    peach = cursor_fg(raw) or get(raw, "regular7") or 0xf5e0dc,
    blue = get(raw, "regular4") or get(raw, "urls") or 0x89b4fa,
    mauve = get(raw, "regular5") or 0xf5c2e7,
    red = get(raw, "regular1") or 0xf38ba8,
    green = get(raw, "regular2") or 0xa6e3a1,
    yellow = get(raw, "regular3") or 0xf9e2af,
    teal = get(raw, "regular6") or 0x94e2d5,
  }
end

local colors = palette()
local function hex(n)
  return string.format("#%06x", n)
end

local M = {
  box = hex(colors.surface0),
  overrides = {
    rosewater = hex(colors.peach),
    flamingo = hex(colors.peach),
    pink = hex(colors.mauve),
    mauve = hex(colors.mauve),
    red = hex(colors.red),
    maroon = hex(colors.red),
    peach = hex(colors.peach),
    yellow = hex(colors.yellow),
    green = hex(colors.green),
    teal = hex(colors.teal),
    sky = hex(colors.blue),
    sapphire = hex(colors.blue),
    blue = hex(colors.blue),
    lavender = hex(colors.mauve),
    text = hex(colors.text),
    subtext1 = hex(colors.subtext1),
    subtext0 = hex(colors.subtext0),
    overlay2 = hex(colors.overlay2),
    overlay1 = hex(colors.overlay1),
    overlay0 = hex(colors.overlay0),
    surface2 = hex(colors.surface2),
    surface1 = hex(colors.surface1),
    surface0 = hex(colors.surface0),
    base = hex(colors.base),
    mantle = hex(colors.mantle),
    crust = hex(colors.crust),
  },
}

return M
