pub fn samples(mut sample: impl FnMut(&str, &str)) {
    sample("short", "前文 **粗体** 接着 *斜体* 后文。");
    sample("plain", &"普通文字🌏".repeat(4096));
    sample(
        "sparse",
        &format!("{} **粗体** 接着 *斜体* 后文。", "普通文字🌏".repeat(4096)),
    );
    sample("flat", &"前 **粗体** *斜体* ".repeat(2048));
    sample("mixed", &"前文 **粗体 *斜体* 粗体** 后文。".repeat(1536));
    sample(
        "nested",
        &format!("{}x{}", "**a ".repeat(8192), " b**".repeat(8192)),
    );
    sample("unmatched", &"**a ".repeat(16384));
    sample("one_pair", &format!("{}**x**", "**a ".repeat(16384)));
    sample(
        "single_run",
        &format!("{}文{}", "*".repeat(32768), "*".repeat(32768)),
    );
    sample("partial", &"***a*b** x **a*b*** ".repeat(3072));
}
