/* Taken from https://github.com/djpohly/dwl/issues/466 */
#include <string.h>

#define COLOR(hex)    { ((hex >> 24) & 0xFF) / 255.0f, \
                        ((hex >> 16) & 0xFF) / 255.0f, \
                        ((hex >> 8) & 0xFF) / 255.0f, \
                        (hex & 0xFF) / 255.0f }
/* appearance */
static const int sloppyfocus               = 1;  /* focus follows mouse */
static const int bypass_surface_visibility = 0;  /* 1 means idle inhibitors will disable idle tracking even if it's surface isn't visible  */
static const unsigned int borderpx         = 2;  /* border pixel of windows */
static const unsigned int snap             = 32; /* snap pixel */
static float rootcolor[]                   = COLOR(0x1f1f1fff); /* monochrome base */
static float bordercolor[]                 = COLOR(0x333333ff); /* monochrome surface0 */
static float focuscolor[]                  = COLOR(0x484848ff); /* monochrome surface1 */
static float urgentcolor[]                 = COLOR(0xf38ba8ff); /* red */
/* Fullscreen backdrop (xdg-protocol); follows the terminal background. Set the
 * alpha to zero to restore the old transparent behavior. */
static float fullscreen_bg[]               = COLOR(0x1f1f1fff);

/* Follow ~/.config/foot/foot.ini at startup (no rebuild needed when the
 * terminal colors change). Background/foreground drive the neutral borders,
 * regular1 (ANSI red) is used for urgent windows. */
static unsigned int
theme_hex(const char *s)
{
	unsigned int v = 0;
	int n = 0;
	while (*s == ' ' || *s == '\t')
		s++;
	if (*s == '#')
		s++;
	else if (s[0] == '0' && (s[1] == 'x' || s[1] == 'X'))
		s += 2;
	for (; n < 8; n++, s++) {
		unsigned int d;
		if (*s >= '0' && *s <= '9')
			d = *s - '0';
		else if (*s >= 'a' && *s <= 'f')
			d = *s - 'a' + 10;
		else if (*s >= 'A' && *s <= 'F')
			d = *s - 'A' + 10;
		else
			break;
		v = (v << 4) | d;
	}
	if (n == 6)
		return 0xff000000u | v;
	if (n == 8) /* #RRGGBBAA -> 0xAARRGGBB */
		return ((v & 0xFF) << 24) | (v >> 8);
	return 0;
}

static void
theme_set(float dst[4], unsigned int c)
{
	dst[0] = ((c >> 16) & 0xFF) / 255.0f;
	dst[1] = ((c >> 8) & 0xFF) / 255.0f;
	dst[2] = (c & 0xFF) / 255.0f;
	dst[3] = ((c >> 24) & 0xFF) / 255.0f;
}

static unsigned int
theme_mix(unsigned int a, unsigned int b, float t)
{
	float ar = (a >> 16) & 0xFF, ag = (a >> 8) & 0xFF, ab = a & 0xFF;
	float br = (b >> 16) & 0xFF, bg = (b >> 8) & 0xFF, bb = b & 0xFF;
	unsigned int r = ar + (br - ar) * t + 0.5f;
	unsigned int g = ag + (bg - ag) * t + 0.5f;
	unsigned int bl = ab + (bb - ab) * t + 0.5f;
	return 0xff000000u | (r << 16) | (g << 8) | bl;
}

__attribute__((constructor))
static void
theme_load(void)
{
	const char *xdg = getenv("XDG_CONFIG_HOME");
	const char *home = getenv("HOME");
	char path[4096];
	FILE *f;
	unsigned int bg = 0, fg = 0, red = 0;
	int colors = 0;
	char line[512];

	if (xdg && *xdg)
		snprintf(path, sizeof(path), "%s/foot/foot.ini", xdg);
	else if (home)
		snprintf(path, sizeof(path), "%s/.config/foot/foot.ini", home);
	else
		return;
	f = fopen(path, "r");
	if (!f)
		return;

	while (fgets(line, sizeof(line), f)) {
		char *p = line;
		char *eq;
		char *end;
		unsigned int c;
		while (*p == ' ' || *p == '\t')
			p++;
		if (*p == '[') {
			colors = strncmp(p, "[colors", 7) == 0;
			continue;
		}
		if (!colors || *p == '#' || *p == '\n' || *p == '\r')
			continue;
		eq = strchr(p, '=');
		if (!eq)
			continue;
		*eq = '\0';
		end = eq;
		while (end > p && (end[-1] == ' ' || end[-1] == '\t' || end[-1] == '\r'))
			end--;
		*end = '\0';
		c = theme_hex(eq + 1);
		if (!c)
			continue;
		if (!strcmp(p, "background"))
			bg = c;
		else if (!strcmp(p, "foreground"))
			fg = c;
		else if (!strcmp(p, "regular1"))
			red = c;
	}
	fclose(f);

	if (bg) {
		theme_set(rootcolor, bg);
		theme_set(fullscreen_bg, bg);
	}
	if (bg && fg) {
		theme_set(bordercolor, theme_mix(bg, fg, 0.11f));
		theme_set(focuscolor, theme_mix(bg, fg, 0.225f));
	}
	if (red)
		theme_set(urgentcolor, red);
}

/* tagging - TAGCOUNT must be no greater than 31 */
#define TAGCOUNT (9)

/* logging */
static int log_level = WLR_ERROR;

static const Rule rules[] = {
	/* app_id             title       tags mask     isfloating   monitor */
	{ "Gimp",             NULL,       0,            1,           -1 }, /* Start on currently visible tags floating, not tiled */
	{ "firefox",          NULL,       1 << 8,       0,           -1 }, /* Start on ONLY tag "9" */
    /* default/example rule: can be changed but cannot be eliminated; at least one rule must exist */
};

/* layout(s) */
static const Layout layouts[] = {
	/* symbol     arrange function */
	{ "[]=",      tile },
	{ "><>",      NULL },    /* no layout function means floating behavior */
	{ "[M]",      monocle },
};

/* monitors */
/* (x=-1, y=-1) is reserved as an "autoconfigure" monitor position indicator
 * WARNING: negative values other than (-1, -1) cause problems with Xwayland clients due to
 * https://gitlab.freedesktop.org/xorg/xserver/-/issues/899 */
static const MonitorRule monrules[] = {
   /* name        mfact  nmaster scale layout       rotate/reflect                x    y
    * example of a HiDPI laptop monitor:
    { "eDP-1",    0.5f,  1,      2,    &layouts[0], WL_OUTPUT_TRANSFORM_NORMAL,   -1,  -1 }, */
	{ NULL,       0.55f, 1,      1,    &layouts[0], WL_OUTPUT_TRANSFORM_NORMAL,   -1,  -1 },
	/* default monitor rule: can be changed but cannot be eliminated; at least one monitor rule must exist */
};

/* keyboard */
static const struct xkb_rule_names xkb_rules = {
	/* can specify fields: rules, model, layout, variant, options */
	/* example:
	.options = "ctrl:nocaps",
	*/
	.options = NULL,
};

static const int repeat_rate = 25;
static const int repeat_delay = 600;

/* Trackpad */
static const int tap_to_click = 1;
static const int tap_and_drag = 1;
static const int drag_lock = 1;
static const int natural_scrolling = 0;
static const int disable_while_typing = 1;
static const int left_handed = 0;
static const int middle_button_emulation = 0;
/* You can choose between:
LIBINPUT_CONFIG_SCROLL_NO_SCROLL
LIBINPUT_CONFIG_SCROLL_2FG
LIBINPUT_CONFIG_SCROLL_EDGE
LIBINPUT_CONFIG_SCROLL_ON_BUTTON_DOWN
*/
static const enum libinput_config_scroll_method scroll_method = LIBINPUT_CONFIG_SCROLL_2FG;

/* You can choose between:
LIBINPUT_CONFIG_CLICK_METHOD_NONE
LIBINPUT_CONFIG_CLICK_METHOD_BUTTON_AREAS
LIBINPUT_CONFIG_CLICK_METHOD_CLICKFINGER
*/
static const enum libinput_config_click_method click_method = LIBINPUT_CONFIG_CLICK_METHOD_BUTTON_AREAS;

/* You can choose between:
LIBINPUT_CONFIG_SEND_EVENTS_ENABLED
LIBINPUT_CONFIG_SEND_EVENTS_DISABLED
LIBINPUT_CONFIG_SEND_EVENTS_DISABLED_ON_EXTERNAL_MOUSE
*/
static const uint32_t send_events_mode = LIBINPUT_CONFIG_SEND_EVENTS_ENABLED;

/* You can choose between:
LIBINPUT_CONFIG_ACCEL_PROFILE_FLAT
LIBINPUT_CONFIG_ACCEL_PROFILE_ADAPTIVE
*/
static const enum libinput_config_accel_profile accel_profile = LIBINPUT_CONFIG_ACCEL_PROFILE_ADAPTIVE;
static const double accel_speed = 0.0;

/* You can choose between:
LIBINPUT_CONFIG_TAP_MAP_LRM -- 1/2/3 finger tap maps to left/right/middle
LIBINPUT_CONFIG_TAP_MAP_LMR -- 1/2/3 finger tap maps to left/middle/right
*/
static const enum libinput_config_tap_button_map button_map = LIBINPUT_CONFIG_TAP_MAP_LRM;

/* Super (Windows) key */
#define MODKEY WLR_MODIFIER_LOGO

#define TAGKEYS(KEY,TAG) \
	{ MODKEY,                    KEY,            view,            {.ui = 1 << TAG} }, \
	{ MODKEY|WLR_MODIFIER_CTRL,  KEY,            toggleview,      {.ui = 1 << TAG} }, \
	{ MODKEY|WLR_MODIFIER_SHIFT, KEY,            tag,             {.ui = 1 << TAG} }, \
	{ MODKEY|WLR_MODIFIER_CTRL|WLR_MODIFIER_SHIFT,KEY,toggletag,  {.ui = 1 << TAG} }

/* helper for spawning shell commands in the pre dwm-5.0 fashion */
#define SHCMD(cmd) { .v = (const char*[]){ "/bin/sh", "-c", cmd, NULL } }

/* commands */
static const char *termcmd[] = { "foot", NULL };

static const Key keys[] = {
	/* modifier                  key                  function          argument */
	{ MODKEY|WLR_MODIFIER_SHIFT, XKB_KEY_Return,      spawn,            {.v = termcmd} },
	{ MODKEY,                    XKB_KEY_q,           spawn,            {.v = (const char *[]){ "qutebrowser", NULL } } },
	{ MODKEY,                    XKB_KEY_j,           focusstack,       {.i = +1} },
	{ MODKEY,                    XKB_KEY_k,           focusstack,       {.i = -1} },
	{ MODKEY,                    XKB_KEY_i,           incnmaster,       {.i = +1} },
	{ MODKEY,                    XKB_KEY_d,           incnmaster,       {.i = -1} },
	{ MODKEY,                    XKB_KEY_h,           setmfact,         {.f = -0.05f} },
	{ MODKEY,                    XKB_KEY_l,           setmfact,         {.f = +0.05f} },
	{ MODKEY,                    XKB_KEY_Return,      zoom,             {0} },
	{ MODKEY,                    XKB_KEY_Tab,         view,             {0} },
	{ MODKEY|WLR_MODIFIER_SHIFT, XKB_KEY_c,           killclient,       {0} },
	{ MODKEY,                    XKB_KEY_t,           setlayout,        {.v = &layouts[0]} },
	{ MODKEY,                    XKB_KEY_f,           setlayout,        {.v = &layouts[1]} },
	{ MODKEY,                    XKB_KEY_m,           setlayout,        {.v = &layouts[2]} },
	{ MODKEY|WLR_MODIFIER_SHIFT, XKB_KEY_f,           togglefullscreen, {0} },
	{ MODKEY,                    XKB_KEY_e,           togglefullscreen, {0} },
	{ MODKEY,                    XKB_KEY_space,       setlayout,        {0} },
	{ MODKEY|WLR_MODIFIER_SHIFT, XKB_KEY_space,       togglefloating,   {0} },
	{ MODKEY,                    XKB_KEY_0,           view,             {.ui = ~0} },
	{ MODKEY|WLR_MODIFIER_SHIFT, XKB_KEY_0,           tag,              {.ui = ~0} },
	{ MODKEY,                    XKB_KEY_comma,       focusmon,         {.i = WLR_DIRECTION_LEFT} },
	{ MODKEY,                    XKB_KEY_period,      focusmon,         {.i = WLR_DIRECTION_RIGHT} },
	{ MODKEY|WLR_MODIFIER_SHIFT, XKB_KEY_comma,       tagmon,           {.i = WLR_DIRECTION_LEFT} },
	{ MODKEY|WLR_MODIFIER_SHIFT, XKB_KEY_period,      tagmon,           {.i = WLR_DIRECTION_RIGHT} },
	TAGKEYS(                     XKB_KEY_1,           0),
	TAGKEYS(                     XKB_KEY_2,           1),
	TAGKEYS(                     XKB_KEY_3,           2),
	TAGKEYS(                     XKB_KEY_4,           3),
	TAGKEYS(                     XKB_KEY_5,           4),
	TAGKEYS(                     XKB_KEY_6,           5),
	TAGKEYS(                     XKB_KEY_7,           6),
	TAGKEYS(                     XKB_KEY_8,           7),
	TAGKEYS(                     XKB_KEY_9,           8),
	{ MODKEY|WLR_MODIFIER_SHIFT, XKB_KEY_q,           quit,             {0} },

	/* scripts and tools (see ~/.local/bin) */
	{ MODKEY|WLR_MODIFIER_SHIFT, XKB_KEY_l,           spawn,            SHCMD("$HOME/.local/bin/lock") },
	{ MODKEY,                    XKB_KEY_a,           spawn,            SHCMD("$HOME/.local/bin/menu -r") },
	{ MODKEY,                    XKB_KEY_v,           spawn,            SHCMD("$HOME/.local/bin/clipboard history") },
	{ MODKEY,                    XKB_KEY_n,           spawn,            SHCMD("$HOME/.local/bin/notif history") },
	{ MODKEY,                    XKB_KEY_p,           spawn,            SHCMD("$HOME/.local/bin/pass") },
	{ MODKEY,                    XKB_KEY_w,           spawn,            SHCMD("$HOME/.local/bin/wifi") },
	{ MODKEY|WLR_MODIFIER_SHIFT, XKB_KEY_b,           spawn,            SHCMD("$HOME/.local/bin/bluetooth") },
	{ MODKEY,                    XKB_KEY_x,           spawn,            SHCMD("$HOME/.local/bin/display") },
	{ MODKEY,                    XKB_KEY_s,           spawn,            SHCMD("$HOME/.local/bin/capture shot") },
	{ MODKEY|WLR_MODIFIER_SHIFT, XKB_KEY_s,           spawn,            SHCMD("$HOME/.local/bin/capture shot area") },
	{ MODKEY,                    XKB_KEY_r,           spawn,            SHCMD("$HOME/.local/bin/capture rec") },
	{ MODKEY|WLR_MODIFIER_SHIFT, XKB_KEY_r,           spawn,            SHCMD("$HOME/.local/bin/capture rec area") },
	{ MODKEY,                    XKB_KEY_equal,       spawn,            SHCMD("$HOME/.local/bin/brightness up") },
	{ MODKEY,                    XKB_KEY_minus,       spawn,            SHCMD("$HOME/.local/bin/brightness down") },
	{ MODKEY|WLR_MODIFIER_SHIFT, XKB_KEY_equal,       spawn,            SHCMD("$HOME/.local/bin/volume up") },
	{ MODKEY|WLR_MODIFIER_SHIFT, XKB_KEY_minus,       spawn,            SHCMD("$HOME/.local/bin/volume down") },
	{ MODKEY|WLR_MODIFIER_SHIFT, XKB_KEY_m,           spawn,            SHCMD("$HOME/.local/bin/volume mute") },
	{ MODKEY,                    XKB_KEY_bracketright, spawn,           SHCMD("$HOME/.local/bin/setbg next") },
	{ MODKEY,                    XKB_KEY_bracketleft, spawn,            SHCMD("$HOME/.local/bin/setbg prev") },

	/* Ctrl-Alt-Backspace and Ctrl-Alt-Fx used to be handled by X server */
	{ WLR_MODIFIER_CTRL|WLR_MODIFIER_ALT,XKB_KEY_BackSpace, quit, {0} },
	/* Ctrl-Alt-Fx is used to switch to another VT, if you don't know what a VT is
	 * do not remove them.
	 */
#define CHVT(n) { WLR_MODIFIER_CTRL|WLR_MODIFIER_ALT,XKB_KEY_F##n, chvt, {.ui = (n)} }
	CHVT(1), CHVT(2), CHVT(3), CHVT(4), CHVT(5), CHVT(6),
	CHVT(7), CHVT(8), CHVT(9), CHVT(10), CHVT(11), CHVT(12),
};

static const Button buttons[] = {
	{ MODKEY, BTN_LEFT,   moveresize,     {.ui = CurMove} },
	{ MODKEY, BTN_MIDDLE, togglefloating, {0} },
	{ MODKEY, BTN_RIGHT,  moveresize,     {.ui = CurResize} },
};

static const Axis axes[] = {
	/* example of volume control:
	{ MODKEY, AxisUp,   spawn, SHCMD("volume-up_EXAMPLE") },
	{ MODKEY, AxisDown, spawn, SHCMD("volume-down_EXAMPLE") }, */
	{ 0, 0, NULL, {0} },
	/* does nothing, but the array cannot be empty */
};
