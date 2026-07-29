.PHONY: dev shot scroll clean

X ?= 0
Y ?= 0
WIDTH ?= 1000
HEIGHT ?= 700
SECONDS ?= 15
INTERVAL_MS ?= 120
FIXED_TOP ?= 370
OUTPUT ?= dev-shot.png

dev: shot

shot:
	cargo run -- shot \
		--x $(X) --y $(Y) \
		--width $(WIDTH) --height $(HEIGHT) \
		--output $(OUTPUT)

scroll: OUTPUT = dev-scroll.png
scroll:
	cargo run -- scroll \
		--x $(X) --y $(Y) \
		--width $(WIDTH) --height $(HEIGHT) \
		--seconds $(SECONDS) --interval-ms $(INTERVAL_MS) \
		--fixed-top $(FIXED_TOP) --output $(OUTPUT)

clean:
	cargo clean
	$(RM) dev-shot.png dev-scroll.png
