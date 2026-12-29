package main

import (
	"bufio"
	"bytes"
	"fmt"
	"os"
	"strconv"
	"syscall"
	"unicode/utf8"
	"unsafe"

	"github.com/88250/lute"
)

func query(proc *syscall.LazyProc) uint64 {
	var value uint64
	ok, _, err := proc.Call(uintptr(unsafe.Pointer(&value)))
	if ok == 0 {
		panic(err)
	}
	return value
}

func renderer() *lute.Lute {
	md := lute.New()
	md.SetGFMTable(true)
	md.SetGFMStrikethrough(true)
	md.SetGFMStrikethrough1(true)
	md.SetLinkRef(true)
	md.SetSoftBreak2HardBreak(false)
	md.SetCodeSyntaxHighlight(false)
	md.SetAutoSpace(false)
	md.SetFixTermTypo(false)
	md.SetEmoji(false)
	md.SetHeadingID(false)
	md.SetFootnotes(false)
	md.SetGFMTaskListItem(false)
	md.SetGFMAutoLink(false)
	md.SetInlineMath(false)
	md.SetYamlFrontMatter(false)
	return md
}

func run() string {
	if len(os.Args) != 3 || os.Args[1] != "lute" {
		return "args"
	}
	source, err := os.ReadFile(os.Args[2])
	if err != nil {
		return "input"
	}
	if !utf8.Valid(source) {
		return "utf8"
	}

	kernel := syscall.NewLazyDLL("kernel32.dll")
	counter := kernel.NewProc("QueryPerformanceCounter")
	frequency := query(kernel.NewProc("QueryPerformanceFrequency"))
	md := renderer()
	work := make([]byte, len(source), len(source)+1)
	copy(work, source)
	html := md.Markdown("", work)
	restore := !bytes.Equal(source, work)
	size := uint64(len(html))
	if _, err = fmt.Printf("OK %d\n", size); err != nil {
		return "output"
	}
	if _, err = os.Stdout.Write(html); err != nil {
		return "output"
	}

	commands := bufio.NewScanner(os.Stdin)
	for commands.Scan() {
		n, err := strconv.ParseUint(commands.Text(), 10, 53)
		if err != nil {
			return "count"
		}
		if n == 0 {
			return ""
		}
		if size > (1<<53-1)/n {
			return "count"
		}
		var total uint64
		start := query(counter)
		for range n {
			if restore {
				copy(work, source)
			}
			total += uint64(len(md.Markdown("", work)))
		}
		ticks := query(counter) - start
		elapsed := ticks/frequency*1e9 + ticks%frequency*1e9/frequency
		if total != size*n {
			return "drift"
		}
		if _, err = fmt.Printf("%d %d\n", elapsed, total); err != nil {
			return "output"
		}
	}
	if commands.Err() != nil {
		return "count"
	}
	return ""
}

func main() {
	defer func() {
		if recover() != nil {
			fmt.Println("ERR render")
			os.Exit(1)
		}
	}()
	if code := run(); code != "" {
		fmt.Println("ERR", code)
		os.Exit(1)
	}
}
