# C ABI, C++ and C#

`ferrochart-ffi` exposes `ferrochart.h` and renders into a host-owned native
window or an RGBA buffer. Use this API for native bindings; do not translate
JavaScript method names into invented C functions.

## Build and link

From the FerroChart source checkout:

```bash
cargo build -p ferrochart-ffi --release
```

The header is `crates/ferrochart-ffi/include/ferrochart.h`. Link against the
library in `target/release`: `libferrochart.so`, `libferrochart.dylib` or
`ferrochart.dll` for the platform, or the generated static library. Configure
your application's library search path for runtime loading.

For example, save the program below as `chart.c` in the checkout root. On
Linux or macOS, compile and link it after building the library:

```bash
cc -std=c11 chart.c -Icrates/ferrochart-ffi/include -Ltarget/release -lferrochart -o chart-example
```

Run `./chart-example` with `target/release` on the dynamic loader's search path
(`LD_LIBRARY_PATH` on Linux or `DYLD_LIBRARY_PATH` on macOS).

## Minimal offscreen render

This complete C program creates a chart, loads bars, renders a buffer and
releases its resources. The buffer is straight RGBA image data, not a PNG.

```c
#include "ferrochart.h"
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

int main(void) {
    FerroChartOptions options = { .size = sizeof options };
    ferrochart_options_default(&options);
    options.theme = FERROCHART_THEME_DARK;
    options.width = 640;
    options.height = 400;
    options.dpr = 1;

    FerroChart *chart = NULL;
    if (ferrochart_create(&options, &chart) != FERROCHART_OK) {
        fprintf(stderr, "%s\n", ferrochart_last_error());
        return 1;
    }

    uint64_t candles;
    int64_t time[] = {1735689600000, 1735689660000, 1735689720000};
    double open[] = {100, 102, 101}, high[] = {103, 104, 105};
    double low[] = {99, 100, 100}, close[] = {102, 101, 104};
    uint32_t width, height;
    uint8_t *pixels = NULL;
    int result = 1;

    if (ferrochart_add_series(chart, FERROCHART_MAIN_PANE,
                             "candlestick", NULL, &candles) != FERROCHART_OK)
        goto done;
    if (ferrochart_set_data_ohlc(chart, candles, time, open, high, low,
                               close, NULL, 3) != FERROCHART_OK)
        goto done;
    if (ferrochart_pixel_size(chart, &width, &height) != FERROCHART_OK)
        goto done;
    size_t stride = (size_t)width * 4;
    size_t bytes = stride * height;
    pixels = malloc(bytes);
    if (!pixels) {
        fprintf(stderr, "Could not allocate image buffer\n");
        ferrochart_destroy(chart);
        return 1;
    }
    if (ferrochart_render_rgba(chart, 0.0, pixels, stride, bytes) != FERROCHART_OK)
        goto done;
    /* Encode or display pixels here before releasing the buffer. */
    result = 0;

done:
    if (result != 0) fprintf(stderr, "%s\n", ferrochart_last_error());
    free(pixels);
    ferrochart_destroy(chart);
    return result;
}
```

## Binding contract

| Boundary | Rule |
|---|---|
| Status codes | Most operations return `FERROCHART_OK` or a negative `FERROCHART_ERR_*`; follow the header for each function. |
| Errors | Read `ferrochart_last_error()` on the calling thread after a failure. |
| Structs | Initialize `size = sizeof(struct)` for inputs and outputs. |
| Units | IDs are `uint64_t`; times are UTC milliseconds; sizes are CSS pixels; colors are `0xRRGGBBAA`. |
| Ownership | Call `ferrochart_destroy(chart)` once the chart is no longer needed. Free owned `char *` results with `ferrochart_free_string`; do not free borrowed `const char *` values such as `ferrochart_last_error()`. |
| Threading | Use a chart from one thread; a macOS window chart belongs on the main thread. |

For window rendering, attach the host window with `ferrochart_attach_window`,
call `ferrochart_resize` on resize, and render using `ferrochart_render` when
`ferrochart_needs_redraw` returns 1. Use the documented platform handle type
rather than passing a toolkit object directly.

Forward input using `ferrochart_handle_input`; drain `ferrochart_poll_event`
while it returns 1. Initialize the `FerroChartEvent.size` field first.
Indicator parameters are a JSON object (or `NULL` for defaults) passed to
`ferrochart_add_indicator`; `ferrochart_indicator_names()` lists names.

For C#, start from `examples/csharp`: `Native.cs` contains P/Invoke
declarations, and `Chart.cs` wraps status codes. Match native ABI layouts
instead of inventing managed structs from JavaScript types.

Source: [C, C++ and C# guide](https://ferrochart.com/docs/native).
