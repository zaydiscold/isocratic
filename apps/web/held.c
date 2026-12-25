/* Where the engine is kept between two calls. Blood has no place of its own for that. */
static unsigned long long held;
unsigned long long iso_held(void) { return held; }
void iso_hold(unsigned long long engine) { held = engine; }
/* And what the page showed last. */
static unsigned long long shown;
unsigned long long iso_shown(void) { return shown; }
void iso_show(unsigned long long page) { shown = page; }

/* The caller has just allocated n bytes. Use the wasm bulk memory instructions. */
void iso_zero(unsigned at, unsigned n) { __builtin_memset((void *)at, 0, n); }
void iso_copy(unsigned at, const unsigned char *src, unsigned n) {
    __builtin_memcpy((void *)at, src, n);
}

/* split.py moves the initializer to the tools module. A fresh instance starts with zero here. */
static volatile unsigned tools = 0x6d19bf43;
unsigned iso_tools(void) { return tools; }
