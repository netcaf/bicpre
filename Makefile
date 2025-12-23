.PHONY: build release install clean

PREFIX ?= /usr/local
LIBDIR ?= $(PREFIX)/lib
CONFDIR ?= /etc/bicpre

build:
	cargo +nightly build

release:
	cargo +nightly build --release

# 交叉编译 aarch64
aarch64:
	rustup target add aarch64-unknown-linux-gnu
	cargo +nightly build --release --target aarch64-unknown-linux-gnu

install: release
	install -d $(DESTDIR)$(LIBDIR)
	install -m 755 target/release/libbicpre.so $(DESTDIR)$(LIBDIR)/
	install -d $(DESTDIR)$(CONFDIR)
	@if [ ! -f $(DESTDIR)$(CONFDIR)/commands.conf ]; then \
		install -m 644 commands.conf.example $(DESTDIR)$(CONFDIR)/commands.conf; \
	fi

uninstall:
	rm -f $(DESTDIR)$(LIBDIR)/libbicpre.so
	@echo "注意: 配置文件 $(CONFDIR)/commands.conf 已保留"

clean:
	cargo clean

# 启用系统全局 preload
enable-global:
	@echo "$(LIBDIR)/libbicpre.so" | sudo tee -a /etc/ld.so.preload
	@echo "已添加到 /etc/ld.so.preload"

# 禁用系统全局 preload
disable-global:
	@sudo sed -i '\|$(LIBDIR)/libbicpre.so|d' /etc/ld.so.preload
	@echo "已从 /etc/ld.so.preload 移除"
