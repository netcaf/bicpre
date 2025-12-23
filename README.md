# bicpre

LD_PRELOAD 方式的 mount namespace 隔离库。当配置文件中指定的命令启动时，自动创建私有 mount namespace 并 umount 指定类型的文件系统。

**特点：无 glibc 依赖，纯 syscall 实现，最大兼容性。**

## 编译

```bash
# 需要 Rust nightly（用于 asm! 宏）
rustup default nightly

# 编译
cargo build --release

# 生成的库文件位于
# target/release/libbicpre.so

# 验证无 glibc 依赖
readelf -d target/release/libbicpre.so | grep NEEDED
# 应该没有任何输出
```

### 交叉编译 (aarch64)

```bash
rustup target add aarch64-unknown-linux-gnu
cargo build --release --target aarch64-unknown-linux-gnu
```

## 安装

```bash
# 复制库文件
sudo cp target/release/libbicpre.so /usr/local/lib/

# 创建配置目录
sudo mkdir -p /etc/bicpre

# 复制配置文件
sudo cp commands.conf.example /etc/bicpre/commands.conf

# 编辑配置
sudo vim /etc/bicpre/commands.conf
```

## 使用方法

### 方法1: 环境变量（单次使用）

```bash
LD_PRELOAD=/usr/local/lib/libbicpre.so cat /path/to/file
```

### 方法2: 环境变量（会话级别）

```bash
export LD_PRELOAD=/usr/local/lib/libbicpre.so
# 之后该 shell 中执行的所有命令都会经过 bicpre
```

### 方法3: 系统全局（所有用户）

```bash
# 添加到 /etc/ld.so.preload
echo "/usr/local/lib/libbicpre.so" | sudo tee -a /etc/ld.so.preload
```

### 方法4: 用户级别（~/.bashrc）

```bash
echo 'export LD_PRELOAD=/usr/local/lib/libbicpre.so' >> ~/.bashrc
source ~/.bashrc
```

### 方法5: 通过 wrapper 脚本

创建 `/usr/local/bin/bicpre-exec`:

```bash
#!/bin/bash
LD_PRELOAD=/usr/local/lib/libbicpre.so exec "$@"
```

使用:
```bash
bicpre-exec cat /path/to/file
```

## 配置文件

配置文件位于 `/etc/bicpre/commands.conf`，格式如下：

```
# 注释行
vi
vim
cat
less
```

每行一个命令名（不含路径），空行和以 `#` 开头的行会被忽略。

如果配置文件不存在或为空，使用默认命令列表：
`vi, vim, cat, less, nano, more, head, tail, view, grep, awk, sed`

## 工作原理

1. 当任何程序加载 `libbicpre.so` 时，库的构造函数自动执行
2. 构造函数检查当前进程名是否在配置的命令列表中
3. 如果匹配，则：
   - 调用 `unshare(CLONE_NEWNS)` 创建新的 mount namespace
   - 将根目录设置为 `MS_PRIVATE`，防止挂载事件传播
   - 遍历 `/proc/mounts`，umount 所有类型为 `bic_ecryptfs` 的挂载点
   - 排除 `/qdoc/conf` 及其子目录
4. 原程序继续正常执行，但在隔离的 namespace 中

## 排除目录

以下目录不会被 umount（硬编码）：
- `/qdoc/conf` 及其子目录

## 兼容性

- **无 glibc 符号依赖**：纯 syscall 实现，可在任何 Linux 版本运行
- 使用 `.init_array` section 实现构造函数
- 支持 x86_64 和 aarch64 架构
- 测试环境：Ubuntu 14.04+, CentOS 6+, Debian 8+, Alpine 3.0+, 任意 Linux 2.6.32+

## 调试

```bash
# 查看是否加载
LD_DEBUG=libs LD_PRELOAD=/usr/local/lib/libbicpre.so cat /etc/passwd 2>&1 | grep bicpre

# 检查命名空间
ls -la /proc/self/ns/mnt

# 查看当前挂载点
cat /proc/mounts | grep bic_ecryptfs
```

## 注意事项

1. **权限要求**：`unshare(CLONE_NEWNS)` 需要 `CAP_SYS_ADMIN` 能力或以 root 运行
2. **setuid 程序**：出于安全原因，setuid 程序会忽略 `LD_PRELOAD`
3. **静态链接程序**：`LD_PRELOAD` 对静态链接的程序无效
4. **性能影响**：每次程序启动时会检查配置文件，对性能影响极小

## License

MIT
