package main

import (
	"bytes"
	"fmt"
	"io"
	"os"

	"github.com/88250/lute"
	"github.com/yuin/goldmark"
	"github.com/yuin/goldmark/renderer/html"
)

func main() {
	input, err := io.ReadAll(os.Stdin)
	if err != nil {
		panic(err)
	}
	mode := os.Args[1]
	switch mode {
	case "lute", "protyle", "textmark":
		engine := lute.New()
		if mode != "lute" {
			engine.SetProtyleWYSIWYG(true)
			engine.SetHTMLTag2TextMark(mode == "textmark")
		}
		fmt.Print(engine.MarkdownStr("", string(input)))
	case "goldmark", "goldmark-html":
		engine := goldmark.New()
		if mode == "goldmark-html" {
			engine = goldmark.New(goldmark.WithRendererOptions(html.WithUnsafe()))
		}
		var out bytes.Buffer
		if err := engine.Convert(input, &out); err != nil {
			panic(err)
		}
		fmt.Print(out.String())
	default:
		panic(mode)
	}
}
