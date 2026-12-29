enum Kind {
    K_DOCUMENT, K_HEADING, K_QUOTE, K_LIST, K_ITEM, K_CODE_BLOCK, K_RULE,
    K_EMPH, K_STRONG, K_LINK, K_IMAGE, K_CODE, K_TABLE, K_STRIKE, K_COUNT
};

#if defined(BENCH_MD4C)

static int count_block(MD_BLOCKTYPE type, void *detail, void *state) {
    (void)detail;
    uint64_t *counts = state;
    switch (type) {
        case MD_BLOCK_DOC: counts[K_DOCUMENT]++; break;
        case MD_BLOCK_H: counts[K_HEADING]++; break;
        case MD_BLOCK_QUOTE: counts[K_QUOTE]++; break;
        case MD_BLOCK_OL:
        case MD_BLOCK_UL: counts[K_LIST]++; break;
        case MD_BLOCK_LI: counts[K_ITEM]++; break;
        case MD_BLOCK_CODE: counts[K_CODE_BLOCK]++; break;
        case MD_BLOCK_HR: counts[K_RULE]++; break;
        case MD_BLOCK_TABLE: counts[K_TABLE]++; break;
        default: break;
    }
    return 0;
}

static int count_span(MD_SPANTYPE type, void *detail, void *state) {
    (void)detail;
    uint64_t *counts = state;
    switch (type) {
        case MD_SPAN_EM: counts[K_EMPH]++; break;
        case MD_SPAN_STRONG: counts[K_STRONG]++; break;
        case MD_SPAN_A: counts[K_LINK]++; break;
        case MD_SPAN_IMG: counts[K_IMAGE]++; break;
        case MD_SPAN_CODE: counts[K_CODE]++; break;
        case MD_SPAN_DEL: counts[K_STRIKE]++; break;
        default: break;
    }
    return 0;
}

static int ignore_block(MD_BLOCKTYPE type, void *detail, void *state) {
    (void)type;
    (void)detail;
    (void)state;
    return 0;
}

static int ignore_span(MD_SPANTYPE type, void *detail, void *state) {
    (void)type;
    (void)detail;
    (void)state;
    return 0;
}

static int ignore_text(MD_TEXTTYPE type, const MD_CHAR *data, MD_SIZE size, void *state) {
    (void)type;
    (void)data;
    (void)size;
    (void)state;
    return 0;
}

static void parse(Text input, uint64_t *counts) {
    MD_PARSER parser = {
        .flags = parser_flags,
        .enter_block = counts ? count_block : ignore_block,
        .leave_block = ignore_block,
        .enter_span = counts ? count_span : ignore_span,
        .leave_span = ignore_span,
        .text = ignore_text
    };
    if (md_parse(input.data, (MD_SIZE)input.len, &parser, counts)) fail("parse");
}

#else

static void inspect_tree(cmark_node *document, uint64_t *counts) {
    cmark_iter *cursor = cmark_iter_new(document);
    if (!cursor) fail("iterator");
    cmark_event_type event;
    while ((event = cmark_iter_next(cursor)) != CMARK_EVENT_DONE) {
        if (event != CMARK_EVENT_ENTER) continue;
        cmark_node_type kind = cmark_node_get_type(cmark_iter_get_node(cursor));
        switch (kind) {
            case CMARK_NODE_DOCUMENT: counts[K_DOCUMENT]++; break;
            case CMARK_NODE_HEADING: counts[K_HEADING]++; break;
            case CMARK_NODE_BLOCK_QUOTE: counts[K_QUOTE]++; break;
            case CMARK_NODE_LIST: counts[K_LIST]++; break;
            case CMARK_NODE_ITEM: counts[K_ITEM]++; break;
            case CMARK_NODE_CODE_BLOCK: counts[K_CODE_BLOCK]++; break;
            case CMARK_NODE_THEMATIC_BREAK: counts[K_RULE]++; break;
            case CMARK_NODE_EMPH: counts[K_EMPH]++; break;
            case CMARK_NODE_STRONG: counts[K_STRONG]++; break;
            case CMARK_NODE_LINK: counts[K_LINK]++; break;
            case CMARK_NODE_IMAGE: counts[K_IMAGE]++; break;
            case CMARK_NODE_CODE: counts[K_CODE]++; break;
            default:
#if defined(BENCH_GFM)
                if (kind == CMARK_NODE_TABLE) counts[K_TABLE]++;
                if (kind == CMARK_NODE_STRIKETHROUGH) counts[K_STRIKE]++;
#endif
                break;
        }
    }
    cmark_iter_free(cursor);
}

static void parse(Text input, uint64_t *counts) {
#if defined(BENCH_GFM)
    cmark_parser *parser;
    cmark_node *document = parse_gfm(input, &parser);
#else
    cmark_node *document = cmark_parse_document(input.data, input.len, CMARK_OPT_UNSAFE);
    if (!document) fail("parse");
#endif
    if (counts) inspect_tree(document, counts);
    cmark_node_free(document);
#if defined(BENCH_GFM)
    cmark_parser_free(parser);
#endif
}

#endif

static Text structure(Text input) {
    uint64_t counts[K_COUNT] = {0};
    parse(input, counts);
    if (counts[K_DOCUMENT] != 1) fail("document");
    size_t capacity = K_COUNT * 21;
    Text out = {malloc(capacity), 0};
    if (!out.data) fail("memory");
    for (size_t i = 0; i < K_COUNT; i++) {
        size_t available = capacity - out.len;
        int n = snprintf(out.data + out.len, available, "%s%" PRIu64, i ? " " : "", counts[i]);
        if (n < 0 || (size_t)n >= available) fail("format");
        out.len += (size_t)n;
    }
    return out;
}
