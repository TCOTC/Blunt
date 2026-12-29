#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <errno.h>
#include <fcntl.h>
#include <inttypes.h>
#include <io.h>
#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#if (defined(BENCH_CMARK) + defined(BENCH_GFM) + defined(BENCH_MD4C)) != 1
#error Select one Markdown implementation
#endif

#if defined(BENCH_CMARK)
#include <cmark.h>
#elif defined(BENCH_GFM)
#include <cmark-gfm.h>
#include <cmark-gfm-extension_api.h>
#include <cmark-gfm-core-extensions.h>
#include <registry.h>
#include <strikethrough.h>
#include <table.h>
#elif defined(BENCH_MD4C)
#include <md4c-html.h>
#endif

typedef struct {
    char *data;
    size_t len;
} Text;

static _Noreturn void fail(const char *code) {
    printf("ERR %s\n", code);
    fflush(stdout);
    exit(EXIT_FAILURE);
}

static Text read_input(const char *path) {
    FILE *file = fopen(path, "rb");
    if (!file || _fseeki64(file, 0, SEEK_END) != 0) fail("input");
    int64_t size = _ftelli64(file);
    if (size < 0 || size > INT_MAX || _fseeki64(file, 0, SEEK_SET) != 0) fail("size");
    Text input = {malloc((size_t)size + 1), (size_t)size};
    if (!input.data) fail("memory");
    if (fread(input.data, 1, input.len, file) != input.len || fclose(file)) fail("input");
    if (input.len && !MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, input.data, (int)input.len, NULL, 0))
        fail("utf8");
    input.data[input.len] = 0;
    return input;
}

#if defined(BENCH_MD4C)

static unsigned parser_flags;

static void prepare(const char *id) {
    if (strcmp(id, "md4c") == 0) {
        parser_flags = MD_FLAG_TABLES | MD_FLAG_STRIKETHROUGH;
    } else if (strcmp(id, "md4c-commonmark") != 0) {
        fail("engine");
    }
}

typedef struct {
    Text html;
    size_t capacity;
} Buffer;

static void append(const MD_CHAR *part, MD_SIZE len, void *state) {
    Buffer *out = state;
    if (len == 0) return;
    if (len > SIZE_MAX - out->html.len) fail("size");
    size_t end = out->html.len + len;
    if (end > out->capacity) {
        size_t next = out->capacity <= SIZE_MAX / 2 ? out->capacity * 2 : end;
        out->capacity = next > end ? next : end;
        out->html.data = realloc(out->html.data, out->capacity);
        if (!out->html.data) fail("memory");
    }
    memcpy(out->html.data + out->html.len, part, len);
    out->html.len = end;
}

static Text render(Text input) {
    size_t capacity = input.len ? input.len : 1;
    Buffer out = {{malloc(capacity), 0}, capacity};
    if (!out.html.data) fail("memory");
    if (md_html(input.data, (MD_SIZE)input.len, append, &out, parser_flags, MD_HTML_FLAG_XHTML))
        fail("render");
    return out.html;
}

#else

#if defined(BENCH_GFM)

static cmark_syntax_extension *table;
static cmark_syntax_extension *strike;

static void prepare(const char *id) {
    if (strcmp(id, "cmark-gfm") != 0) fail("engine");
    cmark_gfm_core_extensions_ensure_registered();
    if (atexit(cmark_release_plugins)) fail("extension");
    table = cmark_find_syntax_extension("table");
    strike = cmark_find_syntax_extension("strikethrough");
    if (!table || !strike) fail("extension");
}

static cmark_node *parse_gfm(Text input, cmark_parser **owner) {
    cmark_parser *parser = cmark_parser_new(CMARK_OPT_UNSAFE);
    if (!parser || !cmark_parser_attach_syntax_extension(parser, table) ||
        !cmark_parser_attach_syntax_extension(parser, strike))
        fail("parser");
    cmark_parser_feed(parser, input.data, input.len);
    cmark_node *document = cmark_parser_finish(parser);
    if (!document) fail("parse");
    *owner = parser;
    return document;
}

static char *convert(Text input) {
    cmark_parser *parser;
    cmark_node *document = parse_gfm(input, &parser);
    char *html = cmark_render_html(document, CMARK_OPT_UNSAFE,
                                  cmark_parser_get_syntax_extensions(parser));
    cmark_node_free(document);
    cmark_parser_free(parser);
    return html;
}

#else

static void prepare(const char *id) {
    if (strcmp(id, "cmark") != 0) fail("engine");
}

static char *convert(Text input) {
    return cmark_markdown_to_html(input.data, input.len, CMARK_OPT_UNSAFE);
}

#endif

static Text render(Text input) {
    char *html = convert(input);
    if (!html) fail("render");
    return (Text){html, strlen(html)};
}

#endif

#include "parse.h"

static uint64_t counter(void) {
    LARGE_INTEGER now;
    if (!QueryPerformanceCounter(&now)) fail("clock");
    return (uint64_t)now.QuadPart;
}

static uint64_t batch_size(const char *line) {
    if (*line < '0' || *line > '9') fail("count");
    errno = 0;
    char *end;
    uint64_t count = strtoull(line, &end, 10);
    if (errno || (strcmp(end, "\n") && strcmp(end, "\r\n"))) fail("count");
    return count;
}

int main(int argc, char **argv) {
    if (_setmode(_fileno(stdout), _O_BINARY) == -1 ||
        _setmode(_fileno(stdin), _O_BINARY) == -1) fail("binary");
    if (argc != 3) fail("arguments");
    char *suffix = strrchr(argv[1], '-');
    int parse_only = suffix && !strcmp(suffix, "-parse");
    if (parse_only) *suffix = 0;
    prepare(argv[1]);
    Text input = read_input(argv[2]);
    LARGE_INTEGER clock;
    if (!QueryPerformanceFrequency(&clock) || clock.QuadPart <= 0) fail("clock");
    uint64_t frequency = (uint64_t)clock.QuadPart;
    Text first = parse_only ? structure(input) : render(input);
    size_t units = parse_only ? 1 : first.len;
    printf("OK %" PRIu64 "\n", (uint64_t)first.len);
    if (fwrite(first.data, 1, first.len, stdout) != first.len || fflush(stdout))
        return EXIT_FAILURE;
    free(first.data);
    char line[64];
    while (fgets(line, sizeof(line), stdin)) {
        uint64_t count = batch_size(line);
        if (!count) break;
        if (units && count > UINT64_MAX / units) fail("count");
        uint64_t total = 0;
        uint64_t start = counter();
        if (parse_only) {
            for (; total < count; total++) parse(input, NULL);
        } else {
            for (uint64_t i = 0; i < count; i++) {
                Text html = render(input);
                total += html.len;
                free(html.data);
            }
        }
        uint64_t elapsed = counter() - start;
        uint64_t ns = elapsed / frequency * 1000000000 +
                      elapsed % frequency * 1000000000 / frequency;
        if (total != count * units) fail("unstable");
        printf("%" PRIu64 " %" PRIu64 "\n", ns, total);
        if (fflush(stdout)) return EXIT_FAILURE;
    }
    free(input.data);
    return ferror(stdin) ? EXIT_FAILURE : EXIT_SUCCESS;
}
