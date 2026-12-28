// What describes the block handed to Quick Look (src/thumb/mac.blood): no copy or dispose helpers (0),
// and its size, five words. macOS reads this for as long as any copy of the block is there, which is
// until after the block has been called, so it's a constant and never memory someone frees.
const struct { unsigned long helpers, size; } satchel_quick_shape = { 0, 5 * sizeof(void *) };
