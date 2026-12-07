// A handler that computes, clicked over and over: zgx-c's `compute_bench`
// in Odin (the same algorithm, interface and clicks as its Rust and Luau
// arms). Each click counts the primes below 20,000 and sets a state to that
// plus the clicks so far, and lays out the text showing it.
//
//	CLICKS=200 [BELOW=20000] ./compute_bench
package compute_bench

import "core:fmt"
import "core:os"
import "core:strconv"
import ui "lib:zgx"

below := 20_000

primes :: proc(below: int) -> int {
	found := 0
	for n in 2 ..< below {
		prime := true
		for d := 2; d * d <= n; d += 1 {
			if n % d == 0 {
				prime = false
				break
			}
		}
		found += int(prime)
	}
	return found
}

clicks := 0
run :: proc(found: ui.Int) {
	clicks += 1
	ui.set(found, primes(below) + clicks)
}

main :: proc() {
	n := 200
	if v, ok := os.lookup_env("CLICKS", context.temp_allocator); ok {
		n, _ = strconv.parse_int(v)
	}
	if v, ok := os.lookup_env("BELOW", context.temp_allocator); ok {
		below, _ = strconv.parse_int(v)
	}
	h := ui.headless(400, 300)
	defer ui.destroy(h)
	found := ui.state(0)
	ui.mount(h, ui.column({ui.text({"Primes: ", found}), ui.button({ui.on_click(run, found), "Run"})}))
	for _ in 0 ..< n {
		assert(ui.click(h, "Run"))
	}
	expect := fmt.tprintf("Primes: %d", primes(below) + n)
	assert(ui.has_text(h, expect), expect)
	fmt.printf("odin %d clicks: %s\n", n, expect)
}
