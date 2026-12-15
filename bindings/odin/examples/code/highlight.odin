package code

import "core:strings"
import ui "lib:zgx"

// Syntax colours a line at a time, as the Luau example's lib/highlight:
// a tokenizer per language, given a line and what the line before left
// open, appends the line's spans and returns what it leaves the next. The
// editor asks for the lines in view, and again only for those that change.
//
// States: 0 nothing open, 1 a block comment, 2 a string, 30 and up a Lua
// long string (its level added) or, 80 and up, a long comment.

// Theme tokens, so a light or dark theme colours them its way.
KEYWORD :: ui.Color_Token.Accent
STRING :: ui.Color_Token.Success
NUMBER :: ui.Color_Token.Warning
COMMENT :: ui.Color_Token.Text_Tertiary
TYPE :: ui.Color_Token.Info
MACRO :: ui.Color_Token.Danger

@(private = "file")
is_word :: proc(b: u8) -> bool {return (b >= 'a' && b <= 'z') || (b >= 'A' && b <= 'Z') || b == '_'}
@(private = "file")
is_digit :: proc(b: u8) -> bool {return b >= '0' && b <= '9'}
@(private = "file")
is_alnum :: proc(b: u8) -> bool {return is_word(b) || is_digit(b)}
// The byte at `i`, 0 past the line's end.
@(private = "file")
at :: proc(line: string, i: int) -> u8 {return line[i] if i < len(line) else 0}

// A quoted string's closing quote, from `from` on (past its opening one):
// its index, or -1 if it runs on past the line.
@(private = "file")
closing :: proc(line: string, from: int, quote: u8) -> int {
	for i := from; i < len(line); i += 1 {
		if line[i] == '\\' {
			i += 1
		} else if line[i] == quote {
			return i
		}
	}
	return -1
}

// Where the run of word characters (and, with `dots`, `.`) from `i` ends.
@(private = "file")
word_end :: proc(line: string, i: int, dots := false) -> int {
	e := i
	for e < len(line) && (is_alnum(line[e]) || (dots && line[e] == '.')) {e += 1}
	return e
}

@(private = "file")
span :: proc(spans: ^[dynamic]ui.Span, from, to: int, color: ui.Color_Token) {
	append(spans, ui.Span{from = from, to = to, color = color})
}

RUST_KEYWORDS :: [?]string {
	"as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
	"false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
	"ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type", "unsafe",
	"use", "where", "while",
}
LUA_KEYWORDS :: [?]string {
	"and", "break", "continue", "do", "else", "elseif", "end", "export", "false", "for", "function",
	"if", "in", "local", "nil", "not", "or", "repeat", "return", "then", "true", "type", "until",
	"while",
}
JSON_WORDS :: [?]string{"true", "false", "null"}

@(private = "file")
one_of :: proc(word: string, words: []string) -> bool {
	for w in words {if w == word {return true}}
	return false
}

rust :: proc(line: string, state: u32, spans: ^[dynamic]ui.Span, _: rawptr) -> u32 {
	n := len(line)
	i := 0
	switch state {
	case 1:
		e := strings.index(line, "*/")
		if e < 0 {
			span(spans, 0, n, COMMENT)
			return 1
		}
		span(spans, 0, e + 2, COMMENT)
		i = e + 2
	case 2:
		q := closing(line, 0, '"')
		if q < 0 {
			span(spans, 0, n, STRING)
			return 2
		}
		span(spans, 0, q + 1, STRING)
		i = q + 1
	}
	words := RUST_KEYWORDS
	for i < n {
		b := line[i]
		switch {
		case b == '/' && at(line, i + 1) == '/':
			span(spans, i, n, COMMENT)
			return 0
		case b == '/' && at(line, i + 1) == '*':
			e := strings.index(line[i + 2:], "*/")
			if e < 0 {
				span(spans, i, n, COMMENT)
				return 1
			}
			e += i + 2
			span(spans, i, e + 2, COMMENT)
			i = e + 2
		case b == '"':
			q := closing(line, i + 1, '"')
			if q < 0 {
				span(spans, i, n, STRING)
				return 2
			}
			span(spans, i, q + 1, STRING)
			i = q + 1
		case b == '\'':
			// A character ('a', '\n'), or a lifetime ('a) left as it is.
			q := closing(line, i + 1, '\'')
			if q >= 0 && q - i <= 3 + (2 if at(line, i + 1) == '\\' else 0) {
				span(spans, i, q + 1, STRING)
				i = q + 1
			} else {
				i += 1
			}
		case b == '#' && (at(line, i + 1) == '[' || at(line, i + 2) == '['):
			e := strings.index_byte(line[i:], ']')
			e = n - 1 if e < 0 else e + i
			span(spans, i, e + 1, MACRO)
			i = e + 1
		case is_word(b):
			e := word_end(line, i)
			switch {
			case one_of(line[i:e], words[:]):
				span(spans, i, e, KEYWORD)
			case at(line, e) == '!':
				// A macro.
				span(spans, i, e + 1, MACRO)
				e += 1
			case b >= 'A' && b <= 'Z':
				span(spans, i, e, TYPE)
			}
			i = e
		case is_digit(b):
			e := word_end(line, i, dots = true)
			span(spans, i, e, NUMBER)
			i = e
		case:
			i += 1
		}
	}
	return 0
}

// A long bracket (`[[`, `[==[`) at `i`: its level and where it ends, or
// a level of -1.
@(private = "file")
long_open :: proc(line: string, i: int) -> (level, end: int) {
	if at(line, i) != '[' {return -1, 0}
	e := i + 1
	for at(line, e) == '=' {e += 1}
	if at(line, e) != '[' {return -1, 0}
	return e - i - 1, e + 1
}
// Where the long bracket of `level` closing from `from` ends, or -1.
@(private = "file")
long_close :: proc(line: string, from, level: int) -> int {
	for i := from; i < len(line); i += 1 {
		if line[i] != ']' {continue}
		e := i + 1
		for e < len(line) && line[e] == '=' {e += 1}
		if e - i - 1 == level && at(line, e) == ']' {return e + 1}
	}
	return -1
}

lua :: proc(line: string, state: u32, spans: ^[dynamic]ui.Span, _: rawptr) -> u32 {
	n := len(line)
	i := 0
	if state >= 30 {
		level := int(state) - 30
		comment := level >= 50
		if comment {level -= 50}
		color := COMMENT if comment else STRING
		e := long_close(line, 0, level)
		if e < 0 {
			span(spans, 0, n, color)
			return state
		}
		span(spans, 0, e, color)
		i = e
	}
	words := LUA_KEYWORDS
	for i < n {
		b := line[i]
		switch {
		case b == '-' && at(line, i + 1) == '-':
			level, e := long_open(line, i + 2)
			if level < 0 {
				span(spans, i, n, COMMENT)
				return 0
			}
			close := long_close(line, e, level)
			if close < 0 {
				span(spans, i, n, COMMENT)
				return u32(30 + 50 + level)
			}
			span(spans, i, close, COMMENT)
			i = close
		case b == '[' && (at(line, i + 1) == '[' || at(line, i + 1) == '='):
			level, e := long_open(line, i)
			if level < 0 {
				i += 1
				continue
			}
			close := long_close(line, e, level)
			if close < 0 {
				span(spans, i, n, STRING)
				return u32(30 + level)
			}
			span(spans, i, close, STRING)
			i = close
		case b == '"' || b == '\'' || b == '`':
			q := closing(line, i + 1, b)
			q = n - 1 if q < 0 else q
			span(spans, i, q + 1, STRING)
			i = q + 1
		case is_word(b):
			e := word_end(line, i)
			word := line[i:e]
			if one_of(word, words[:]) {
				span(spans, i, e, KEYWORD)
			} else if word == "ui" || word == "self" {
				span(spans, i, e, TYPE)
			}
			i = e
		case is_digit(b):
			e := word_end(line, i, dots = true)
			span(spans, i, e, NUMBER)
			i = e
		case:
			i += 1
		}
	}
	return 0
}

json :: proc(line: string, _: u32, spans: ^[dynamic]ui.Span, _: rawptr) -> u32 {
	n := len(line)
	i := 0
	words := JSON_WORDS
	for i < n {
		b := line[i]
		switch {
		case b == '"':
			q := closing(line, i + 1, '"')
			q = n - 1 if q < 0 else q
			// A key is followed by its colon.
			after := q + 1
			for after < n && strings.is_space(rune(line[after])) {after += 1}
			span(spans, i, q + 1, TYPE if at(line, after) == ':' else STRING)
			i = q + 1
		case is_digit(b) || b == '-':
			e := i + (1 if b == '-' else 0)
			for e < n && (is_digit(line[e]) || strings.index_byte(".eE+-", line[e]) >= 0) {e += 1}
			if e > i + (1 if b == '-' else 0) {
				span(spans, i, e, NUMBER)
				i = e
			} else {
				i += 1
			}
		case is_word(b):
			e := i
			for e < n && ((line[e] >= 'a' && line[e] <= 'z') || (line[e] >= 'A' && line[e] <= 'Z')) {e += 1}
			if e == i {e = i + 1}
			if one_of(line[i:e], words[:]) {span(spans, i, e, KEYWORD)}
			i = e
		case:
			i += 1
		}
	}
	return 0
}

Language :: enum {
	Text,
	Rust,
	Lua,
	Json,
}
LANGUAGE_NAMES := [Language]string {
	.Text = "Plain Text",
	.Rust = "Rust",
	.Lua  = "Luau",
	.Json = "JSON",
}
HIGHLIGHTERS := [Language]ui.Highlighter {
	.Text = nil,
	.Rust = rust,
	.Lua  = lua,
	.Json = json,
}

// The language a file's name says (`main.rs`: Rust), or plain text.
language_of :: proc(name: string) -> Language {
	dot := strings.last_index_byte(name, '.')
	if dot < 0 {return .Text}
	switch strings.to_lower(name[dot + 1:], context.temp_allocator) {
	case "rs":
		return .Rust
	case "lua", "luau":
		return .Lua
	case "json":
		return .Json
	}
	return .Text
}
