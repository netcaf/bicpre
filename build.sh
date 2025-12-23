#!/bin/bash
set -e

echo "=== bicpre 多架构编译 + 打包 ==="
echo ""

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

# 支持的目标架构
TARGETS=(
    "x86_64-unknown-linux-gnu"
    "aarch64-unknown-linux-gnu"
)

# 架构简称映射
declare -A ARCH_NAMES=(
    ["x86_64-unknown-linux-gnu"]="x86_64"
    ["aarch64-unknown-linux-gnu"]="aarch64"
)

# 检查并安装 rust target
check_target() {
    local target=$1
    if ! rustup target list --installed --toolchain nightly | grep -q "$target"; then
        echo "安装 target: $target"
        rustup target add "$target" --toolchain nightly
    fi
}

# 编译单个架构
build_target() {
    local target=$1
    echo "编译 $target ..."
    cargo +nightly build --release --target "$target"
}

# 生成安装脚本头部
generate_installer_header() {
    cat << 'INSTALLER_HEADER'
#!/bin/bash
set -e

# bicpre 自包含安装包 (多架构)
# 用法: sudo ./bicpre-installer.run install
#       sudo ./bicpre-installer.run uninstall

ACTION="${1:-help}"

LIB_NAME="libbicpre.so"
LIB_DIR="/usr/local/lib"
CONF_DIR="/etc/bicpre"
CONF_FILE="commands.conf"
PRELOAD_FILE="/etc/ld.so.preload"
BACKUP_SUFFIX=".bicpre.bak"

# 检测架构
detect_arch() {
    local arch=$(uname -m)
    case "$arch" in
        x86_64|amd64)   echo "x86_64" ;;
        aarch64|arm64)  echo "aarch64" ;;
        *)              echo "" ;;
    esac
}

# 解压指定架构的 so
extract_so() {
    local arch=$1
    local marker="__SO_${arch}__"
    local end_marker="__SO_${arch}_END__"
    
    sed -n "/${marker}/,/${end_marker}/p" "$0" | \
        grep -v "^__SO_" | base64 -d > "$LIB_DIR/$LIB_NAME"
}

# 安装
do_install() {
    echo "=== bicpre 安装 ==="
    echo ""
    
    if [ "$EUID" -ne 0 ]; then
        echo "错误: 请使用 sudo 执行"
        exit 1
    fi
    
    # 检测是否已安装（只要在 preload 中存在就算已安装）
    local lib_path="$LIB_DIR/$LIB_NAME"
    if grep -q "$lib_path" "$PRELOAD_FILE" 2>/dev/null; then
        echo "检测到 bicpre 已安装"
        echo ""
        echo "如需重新安装，请先卸载:"
        echo "  sudo $0 uninstall"
        echo ""
        exit 0
    fi
    
    local arch=$(detect_arch)
    if [ -z "$arch" ]; then
        echo "错误: 不支持的架构 $(uname -m)"
        exit 1
    fi
    echo "检测到架构: $arch"
    
    # 检查安装包是否包含该架构
    if ! grep -q "__SO_${arch}__" "$0"; then
        echo "错误: 安装包不包含架构 $arch"
        exit 1
    fi
    
    # 1. 解压并安装库文件
    echo "[1/3] 安装库文件..."
    mkdir -p "$LIB_DIR"
    extract_so "$arch"
    chmod 755 "$LIB_DIR/$LIB_NAME"
    # echo "  -> $LIB_DIR/$LIB_NAME"
    
    # 2. 创建配置文件
    echo "[2/3] 安装配置文件..."
    mkdir -p "$CONF_DIR"
    
    if [ ! -f "$CONF_DIR/$CONF_FILE" ]; then
        cat > "$CONF_DIR/$CONF_FILE" << 'CONF_EOF'
# bicpre 拦截命令配置
# 每行一个命令名（不含路径）
# 以 # 开头的行为注释

vi
vim
cat
less
nano
more
head
tail
view
grep
awk
sed
CONF_EOF
        chmod 644 "$CONF_DIR/$CONF_FILE"
        # echo "  -> $CONF_DIR/$CONF_FILE"
    else
        echo "  配置已存在，跳过"
    fi
    
    # 3. 启用全局 LD_PRELOAD
    echo "[3/3] 启用全局..."
    
    if [ -f "$PRELOAD_FILE" ]; then
        if ! grep -q "$lib_path" "$PRELOAD_FILE"; then
            cp "$PRELOAD_FILE" "${PRELOAD_FILE}${BACKUP_SUFFIX}"
            #echo "$lib_path" >> "$PRELOAD_FILE"
            #echo "  已添加到 $PRELOAD_FILE"
        else
            echo "  已存在于 $PRELOAD_FILE"
        fi
    else
        #echo "$lib_path" > "$PRELOAD_FILE"
        # echo "  已创建 $PRELOAD_FILE"
        :
    fi
    
    ldconfig 2>/dev/null || true
    
    echo ""
    echo "=== 安装完成 ==="
    echo ""
    echo "配置文件: $CONF_DIR/$CONF_FILE"
    echo "修改配置后立即生效，无需重启"
}

# 卸载
do_uninstall() {
    echo "=== bicpre 卸载 ==="
    echo ""
    
    if [ "$EUID" -ne 0 ]; then
        echo "错误: 请使用 sudo 执行"
        exit 1
    fi
    
    local lib_path="$LIB_DIR/$LIB_NAME"
    
    # 1. 从 ld.so.preload 移除
    echo "[1/3] 禁用全局..."
    if [ -f "$PRELOAD_FILE" ]; then
        if grep -q "$lib_path" "$PRELOAD_FILE"; then
            cp "$PRELOAD_FILE" "${PRELOAD_FILE}${BACKUP_SUFFIX}"
            sed -i "\|$lib_path|d" "$PRELOAD_FILE"
            
            if [ ! -s "$PRELOAD_FILE" ]; then
                rm -f "$PRELOAD_FILE"
                # echo "  已删除空的 $PRELOAD_FILE"
            else
                # echo "  已从 $PRELOAD_FILE 移除"
                :
            fi
        else
            # echo "  不在 $PRELOAD_FILE 中"
            :
        fi
    else
        # echo "  $PRELOAD_FILE 不存在"
        :
    fi
    
    # 2. 删除库文件
    echo "[2/3] 删除库文件..."
    if [ -f "$lib_path" ]; then
        rm -f "$lib_path"
        echo "  已删除"
    else
        echo "  库文件不存在"
    fi
    
    # 3. 删除配置
    echo "[3/3] 删除配置..."
    if [ -d "$CONF_DIR" ]; then
        rm -rf "$CONF_DIR"
        echo "  已删除 $CONF_DIR"
    else
        echo "  配置目录不存在"
    fi
    
    ldconfig 2>/dev/null || true
    
    echo ""
    echo "=== 卸载完成 ==="
}

# 帮助
show_help() {
    cat << EOF
bicpre 安装包

用法: sudo $0 <install|uninstall>

命令:
    install     安装并启用全局
    uninstall   卸载并恢复系统

EOF
}

case "$ACTION" in
    install)    do_install ;;
    uninstall)  do_uninstall ;;
    *)          show_help ;;
esac

exit 0

# ========== 以下为嵌入的二进制数据 ==========
INSTALLER_HEADER
}

# 主流程
main() {
    echo "目标架构: ${TARGETS[*]}"
    echo ""
    
    # 检查 nightly
    if ! rustup run nightly rustc --version &> /dev/null; then
        echo "安装 nightly 工具链..."
        rustup install nightly
    fi
    
    # 编译所有架构
    for target in "${TARGETS[@]}"; do
        check_target "$target"
        build_target "$target"
        echo ""
    done
    
    echo "生成安装包..."
    
    # 生成安装脚本
    generate_installer_header > bicpre-installer.run
    
    # 追加各架构的 so 文件
    for target in "${TARGETS[@]}"; do
        local arch_name="${ARCH_NAMES[$target]}"
        local so_path="target/$target/release/libbicpre.so"
        
        if [ -f "$so_path" ]; then
            echo "__SO_${arch_name}__" >> bicpre-installer.run
            base64 "$so_path" >> bicpre-installer.run
            echo "__SO_${arch_name}_END__" >> bicpre-installer.run
            
            local size=$(du -h "$so_path" | cut -f1)
            echo "  添加: $arch_name ($size)"
            
            # 验证无外部依赖
            if ! readelf -d "$so_path" 2>/dev/null | grep -q "NEEDED"; then
                echo "       ✓ 无外部依赖"
            else
                echo "       ⚠ 存在外部依赖"
            fi
        else
            echo "  跳过: $arch_name (编译失败)"
        fi
    done
    
    chmod +x bicpre-installer.run
    
    echo ""
    echo "=== 打包完成 ==="
    echo ""
    echo "生成文件: bicpre-installer.run"
    echo "文件大小: $(du -h bicpre-installer.run | cut -f1)"
    echo ""
    echo "使用方法:"
    echo "  安装: sudo ./bicpre-installer.run install"
    echo "  卸载: sudo ./bicpre-installer.run uninstall"
}

main