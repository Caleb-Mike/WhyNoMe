#!/usr/bin/env python3
"""Convert inspected local/raw snapshots to WhyNoMe TOML and a readable inventory.

Run from the repository root. Does not modify application configurations.
Codex raw input must come from the installed version's /keymap page, not guesses.
"""
from pathlib import Path
import hashlib
import json
import re
import tomllib

ROOT = Path(__file__).resolve().parents[1]
LOCAL = ROOT / 'local'
RAW = LOCAL / 'raw'
OUT = LOCAL / 'shortcuts'
OUT.mkdir(parents=True, exist_ok=True)
H = Path.home()
FILES = {}
UNBOUND = []
SYMBOLS = dict(zip(
    list(' +-=/\\,.;\'`[]?$(){}"@!:<>%&*^_|~#'),
    'Space Plus Minus Equal Slash Backslash Comma Period Semicolon Apostrophe Grave BracketLeft BracketRight Question Dollar ParenLeft ParenRight BraceLeft BraceRight DoubleQuote At Exclamation Colon Less Greater Percent Ampersand Asterisk Caret Underscore Pipe Tilde Hash'.split()
))
ALIASES = {'return':'Enter','cr':'Enter','esc':'Escape','escape':'Escape','page_up':'PageUp','page_down':'PageDown','page-up':'PageUp','page-down':'PageDown','pageup':'PageUp','pagedown':'PageDown','kp_add':'KpAdd','kp_subtract':'KpSubtract','print':'Print','print_screen':'Print','backtab':'Shift+Tab'}

def token(value):
    if value in SYMBOLS:
        return SYMBOLS[value]
    lower = value.lower()
    if lower in ALIASES:
        return ALIASES[lower]
    if len(value) == 1 and value.isascii() and value.isalnum():
        return value.upper()
    if re.fullmatch(r'f\d+', lower):
        return lower.upper()
    return next((v for v in ['Enter','Tab','Space','Backspace','Delete','Insert','Home','End','Left','Right','Up','Down','Menu','Plus','Minus','Equal','Slash','BracketLeft','BracketRight','Comma','Period'] if v.lower() == lower), value)

def combo(mods, key):
    return '+'.join([m for m in ['Ctrl','Alt','Shift','Super'] if m in mods] + [token(key)])

def row(id, scope, keys, action, source, **meta):
    return dict(id=id, scope=scope, keys=keys, action=action, source=source, enabled=True, **meta)

def digest(*parts):
    return hashlib.sha256('|'.join(parts).encode()).hexdigest()[:12]

def read(name):
    return json.loads((RAW / name).read_text())

# DMS's installed parser resolves niri includes and duplicate keys in config order.
niri = []
dms_global = []
raw_niri = read('niri.json')
for group, binds in raw_niri['binds'].items():
    for b in binds:
        parts = b['key'].split('+')
        mods = [{'Mod':'Super','Control':'Ctrl'}.get(k,k) for k in parts[:-1]]
        keys = [combo(mods, parts[-1])]
        source = H / '.config/niri' / ('dms/binds.kdl' if b['source']=='dms' else 'config.kdl')
        lines = source.read_text().splitlines()
        line = next((i for i,s in enumerate(lines,1) if s.strip().startswith(b['key']+' ')), None)
        src = str(source) + (f':{line}' if line else '')
        note = '（锁屏时也允许）' if b.get('allowWhenLocked') else ''
        item = row('local.niri.'+digest(b['key']), 'desktop', keys, b['desc']+note, src,
                   category=group, original=b['key'], raw_action=b['action'])
        if 'spawn dms ' in b['action']:
            item['id'] = 'local.dms.global.'+digest(b['key'])
            dms_global.append(item)
        else:
            niri.append(item)
FILES['niri'] = niri

# Kitty's own parser resolves defaults, includes and mapping sequences.
kitty = []
zh = {
'copy_to_clipboard':'复制选区','paste_from_clipboard':'粘贴剪贴板','paste_from_selection':'粘贴主选区','pass_selection_to_program':'将选区传给程序',
'scroll_line_up':'向上滚动一行','scroll_line_down':'向下滚动一行','scroll_page_up':'向上滚动一页','scroll_page_down':'向下滚动一页','scroll_home':'滚动到顶部','scroll_end':'滚动到底部',
'show_scrollback':'在分页器打开滚动历史','show_last_command_output':'查看上条命令输出','search_scrollback':'搜索滚动历史','new_window':'新建 Kitty 内窗口','new_os_window':'新建桌面窗口','close_window':'关闭当前 Kitty 内窗口',
'next_window':'下一个 Kitty 内窗口','previous_window':'上一个 Kitty 内窗口','move_window_forward':'向后调整窗口顺序','move_window_backward':'向前调整窗口顺序','move_window_to_top':'将窗口移到首位','start_resizing_window':'进入窗口尺寸调整',
'focus_visible_window':'按提示选择窗口','swap_with_window':'按提示交换窗口','next_tab':'下一个标签页','previous_tab':'上一个标签页','new_tab':'新建标签页','close_tab':'关闭当前标签页','move_tab_forward':'向后移动标签页','move_tab_backward':'向前移动标签页','set_tab_title':'设置标签页标题','next_layout':'切换窗口布局',
'open_url_with_hints':'按提示打开链接','command_palette':'打开命令面板','toggle_fullscreen':'切换全屏','toggle_maximized':'切换最大化','edit_config_file':'编辑 Kitty 配置','load_config_file':'重新加载 Kitty 配置','debug_config':'查看配置调试信息',
'first_window':'切换到窗口 1','second_window':'切换到窗口 2','third_window':'切换到窗口 3','fourth_window':'切换到窗口 4','fifth_window':'切换到窗口 5','sixth_window':'切换到窗口 6','seventh_window':'切换到窗口 7','eighth_window':'切换到窗口 8','ninth_window':'切换到窗口 9','tenth_window':'切换到窗口 10',
}
for b in read('kitty.json'):
    keys = [combo([name for bit,name in [(4,'Ctrl'),(2,'Alt'),(1,'Shift'),(8,'Super')] if k['mods'] & bit], k['key']) for k in b['keys']]
    action = zh.get(b['action'].split()[0], b['action'])
    if b['action'].startswith('scroll_to_prompt '):
        action = '滚动到'+('上一个' if b['action'].endswith('-1') else '下一个')+' Shell 提示符（需要 Shell 集成）'
    if b['action'].startswith('change_font_size '):
        action = {'+2.0':'增大字号','-2.0':'减小字号','0':'恢复默认字号'}[b['action'].split()[-1]]
    if b['action'].startswith('set_background_opacity '):
        action = '调整背景不透明度 '+b['action'].split()[-1]+'（需要允许动态透明度）'
    if b['action'].startswith('kitten '):
        action = '运行 '+b['action']
    if b['action'].startswith('show_kitty_doc'): action='打开 Kitty 文档'
    if b['action'].startswith('kitty_shell'): action='打开 Kitty 控制 Shell'
    if b['action'].startswith('clear_terminal'): action='重置当前终端并清空历史'
    id = {'copy_to_clipboard':'kitty.copy','paste_from_clipboard':'kitty.paste','new_tab':'kitty.new-tab'}.get(b['action'], 'local.kitty.'+digest(*keys))
    kitty.append(row(id,'app:kitty',keys,action,'kitty 0.47.1 本机解析后的默认映射；~/.config/kitty/kitty.conf 未修改 map',category='Kitty',original=' → '.join(keys),raw_action=b['action']))
FILES['kitty'] = kitty

# User-facing Vim mappings. <Plug>/<SNR> are internal targets, not physical keys.
def vim_keys(lhs):
    out=[]
    for part in re.findall(r'<[^>]+>|.', lhs):
        if part.startswith('<'):
            bits=part[1:-1].split('-');mods=[]
            while len(bits)>1 and bits[0].upper() in ['C','S','A','M','D']:
                mods.append({'C':'Ctrl','S':'Shift','A':'Alt','M':'Alt','D':'Super'}[bits.pop(0).upper()])
            out.append(combo(mods,'-'.join(bits)))
        else:
            out.append(combo(['Shift'] if part.isascii() and part.isupper() else [],part))
    return out
scripts = {s['sid']:s['name'] for s in read('vim-scripts.json')}
base = read('vim-global.json')
lsp = read('vim-lsp.json')
base_ids = {(m['lhs'],m['mode']) for m in base}
vim = []
vim_actions = {
'<Space>w':'保存当前文件','<Space>e':'打开原生目录浏览器','<Space><Space>':'清除搜索高亮',
'<C-H>':'切换到左侧窗口','<C-J>':'切换到下方窗口','<C-K>':'切换到上方窗口','<C-L>':'切换到右侧窗口',
'<Tab>':'补全菜单下一项；菜单不可见时插入 Tab','<S-Tab>':'补全菜单上一项；菜单不可见时退格','<CR>':'确认补全；菜单不可见时换行','<C-Space>':'调用 omnifunc 补全（终端需能传递 Ctrl+Space）',
'gd':'跳转定义','gr':'查找引用','K':'显示符号文档','<Space>rn':'重命名符号','<Space>ca':'代码修复／重构','[d':'上一条诊断',']d':'下一条诊断','<Space>f':'同步格式化当前文件','<Space>d':'列出当前文件诊断', 'gx':'使用系统关联程序打开光标下的文件／链接',
}
for m in base + [m for m in lsp if (m['lhs'],m['mode']) not in base_ids]:
    if re.search(r'<(?:plug|snr)>',m['lhs'],re.I): continue
    conditional=(m['lhs'],m['mode']) not in base_ids
    mode={'n':'普通模式','i':'插入模式','x':'可视模式','v':'可视／选择模式'}.get(m['mode'],m['mode'])
    category = mode+('；LSP 缓冲区启用后' if conditional else '')
    source=scripts.get(m['sid'],str(H/'.vimrc'))+':'+str(m['lnum'])
    vim.append(row('local.vim.'+digest(m['mode'],m['lhs']), 'tool:vim', vim_keys(m['lhs']), f'[{category}] '+vim_actions.get(m['lhs'],m['rhs']),source,category=category, original=m['lhs'],raw_action=m['rhs']))
# A curated native-command reference, explicitly distinguished from user mappings.
defaults = [
('i','进入插入模式'),('a','在光标后插入'),('o','在下方新建一行并插入'),('O','在上方新建一行并插入'),('<Esc>','返回普通模式'),
('h','向左移动'),('j','向下移动'),('k','向上移动'),('l','向右移动'),('w','下一个单词开头'),('b','上一个单词开头'),('e','单词末尾'),('0','行首'),('$','行尾'),('gg','文件开头'),('G','文件结尾'),
('<C-d>','向下滚动半页'),('<C-u>','向上滚动半页'),('<C-f>','向下翻页'),('<C-b>','向上翻页'),
('dd','删除当前行'),('yy','复制当前行'),('p','在光标后粘贴'),('P','在光标前粘贴'),('u','撤销'),('<C-r>','重做'),('x','删除当前字符'),('ciw','修改当前单词'),('diw','删除当前单词'),('v','字符可视选择'),('V','行可视选择'),('<C-v>','矩形可视选择'),
('/','开始向前搜索（随后输入模式并回车）'),('?','开始向后搜索（随后输入模式并回车）'),('n','同方向下一处匹配'),('N','反方向下一处匹配'),('%','跳转匹配的括号'),('.','重复上次修改'),
('<C-w>v','垂直分屏'),('<C-w>s','水平分屏'),('<C-w>w','切换下一个窗口'),('<C-w>q','关闭当前窗口'),('<C-]>','跳转标签／定义（tagfunc 可接入 LSP）'),('<C-t>','从标签栈返回'),('<C-o>','返回上一个跳转位置'),('<C-i>','前进到下一个跳转位置'),
]
for lhs,desc in defaults:
    if ('n',lhs) in base_ids:continue
    category='内置常用／插入或可视模式' if lhs=='<Esc>' else '内置常用／普通模式'
    vim.append(row('local.vim.native.'+digest(lhs),'tool:vim',vim_keys(lhs),'['+category+'] '+desc,'Vim 9.2 本机帮助 /usr/share/vim/vim92/doc/index.txt',category=category,original=lhs,raw_action='native command'))
FILES['vim'] = vim

# Installed DMS QML handlers, with each modal represented as an explicit tool scope.
dms = list(dms_global)
def dms_add(group, file, items):
    source='/usr/share/quickshell/dms/'+file
    for key,action in items:
        dms.append(row('local.dms.'+group+'.'+digest(key), 'tool:dms-'+group, [key], '['+group+'] '+action,source,category=group,original=key,raw_action=action))
dms_add('launcher','Modals/DankLauncherV2/LauncherContent.qml:114',[
('Escape','先收起动作面板／清除插件筛选，否则关闭启动器'),('Backspace','搜索为空时清除插件筛选或恢复之前模式'),('Down','选择下一项'),('Up','选择上一项'),('PageDown','向下移动 8 项'),('PageUp','向上移动 8 项'),('Right','网格模式向右选择'),('Left','网格模式向左选择'),('Ctrl+J','选择下一项'),('Ctrl+K','选择上一项'),('Ctrl+N','下一个结果分组'),('Ctrl+P','上一个结果分组'),('Tab','展开动作面板／切换动作（有可用动作时）'),('Shift+Tab','收起动作面板'),('Enter','执行所选结果或所选动作'),('Shift+Enter','调用所选结果的粘贴动作（需结果支持）'),('Menu','打开所选项上下文菜单'),('F10','打开所选项上下文菜单'),('Ctrl+1','显示全部结果'),('Ctrl+2','只显示应用'),('Ctrl+3','文件模式'),('Ctrl+4','插件模式'),('Slash','搜索框为空时进入文件模式'),('Ctrl+S','编辑应用模式中保存更改'),
])
dms_add('clipboard','Modals/Clipboard/ClipboardKeyboardController.qml:56',[
('Escape','先退出键盘导航，再按关闭'),('Down','启用导航／下一项'),('Tab','启用导航／下一项'),('Up','启用导航／上一项；首项时退出导航'),('Shift+Tab','启用导航／上一项；首项时退出导航'),('Ctrl+N','启用导航／下一项'),('Ctrl+J','启用导航／下一项'),('Ctrl+P','启用导航／上一项'),('Ctrl+K','启用导航／上一项'),('Ctrl+C','复制所选项（键盘导航中）'),('Enter','复制所选项（本机 clipboardEnterToPaste=false）'),('Shift+Enter','粘贴所选项（本机 clipboardEnterToPaste=false）'),('Delete','删除所选项（键盘导航中）'),('Shift+Delete','清空全部剪贴板历史并关闭'),('F10','显示／隐藏按键提示'),
])
dms_add('notifications','Modules/Notifications/Center/NotificationKeyboardController.qml:366',[
('Escape','先退出导航，再按关闭'),('Down','启用导航／下一项'),('Up','启用导航／上一项'),('Ctrl+N','启用导航／下一项'),('Ctrl+J','启用导航／下一项'),('Ctrl+P','启用导航／上一项'),('Ctrl+K','启用导航／上一项'),('Tab','下一项（导航中）'),('Shift+Tab','上一项（导航中）'),('Space','展开／收起通知组（导航中）'),('Enter','打开所选通知／执行默认动作（导航中）'),('E','展开／收起通知正文（导航中，按 e）'),('Delete','清除所选通知／组（导航中）'),('Backspace','清除所选通知／组（导航中）'),('Shift+Delete','清除全部通知'),('Shift+Backspace','清除全部通知'),('F10','显示／隐藏按键提示'),
]+[(str(n),f'执行通知第 {n} 个动作（导航中）') for n in range(1,10)])
dms_add('files','Modals/FileBrowser/FileBrowserContent.qml:311',[
('Escape','关闭文件浏览器（允许 Escape 关闭时）'),('F10','显示／隐藏按键提示'),('F1','显示／隐藏文件信息'),('I','显示／隐藏文件信息（按 i）'),('Alt+Left','返回上级目录（到 home 为止）'),('Backspace','返回上级目录（到 home 为止）'),('Tab','启用导航／循环下一项'),('Shift+Tab','循环上一项（导航中）'),('Ctrl+N','启用导航／下一项'),('Ctrl+J','启用导航／下一项'),('Ctrl+P','上一项（导航中）'),('Ctrl+K','上一项（导航中）'),('Ctrl+H','向左选择（导航中）'),('Ctrl+L','启用导航／向右选择'),('Left','向左选择（路径输入框无焦点时）'),('Right','启用导航／向右选择（路径输入框无焦点时）'),('Up','向上选择（导航中）'),('Down','启用导航／向下选择'),('Enter','选择文件／进入目录（导航中）'),('Space','选择文件／进入目录（导航中）'),
])
FILES['dms']=dms

# Codex /keymap supplies actions and alternatives; alternatives are NOT sequences.
def codex_keys(value):
    if value.startswith('leader '):
        value=re.search(r'\(([^)]+)\)',value).group(1)
    out=[]
    for stroke in value.split():
        mods=[]
        while True:
            m=re.match(r'^(ctrl|alt|shift|super)-',stroke)
            if not m:break
            mods.append(m.group(1).title()); stroke=stroke[m.end():]
        out.append(combo(mods,stroke))
    return out
codex=[]
labels=json.loads((ROOT/'scripts/codex-labels.zh-CN.json').read_text())
for b in read('codex.json'):
    if b['keys']=='unbound':UNBOUND.append(b);continue
    for i,alt in enumerate(b['keys'].split(', ')):
        keys=codex_keys(alt)
        group=b['group']
        codex.append(row('local.codex.'+digest(group,b['action'])+f'.{i+1}','tool:codex',keys,'['+group+'] '+labels[b['action']]+'（'+b['action']+'）','codex-cli 0.172.0 /keymap 本机交互页（0 customized）',category=group,original=alt,raw_action=b['action']))
# Hints which are not configurable actions in the /keymap list.
for id,keys,action in [
('mention',['At'],'[Composer] 提及文件（输入 @ 后选择）'),('shell',['Exclamation'],'[Composer] Shell 命令前缀（输入 ! 后编写）'),('commands',['Slash'],'[Composer] 打开斜杠命令菜单'),('paste-image',['Ctrl+V'],'[Composer] 粘贴图片（终端需支持）'),('edit-previous',['Escape','Escape'],'[Composer] 编辑上一条消息'),('agents-left',['Left'],'[Session] 打开 Agents（仅空输入框）'),('subagent-left',['Alt+Left'],'[Session] 前一个子代理（仅空输入框）'),('subagent-right',['Alt+Right'],'[Session] 后一个子代理（仅空输入框）')]:
    codex.append(row('local.codex.hint.'+id,'tool:codex',keys,action,'codex-cli 0.172.0 本机 ? 快捷键提示',category='交互提示',original=' → '.join(keys),raw_action=action))
FILES['codex']=codex

# Every shortcut retains display conditions because schema v1 has no runtime mode field.
def q(s):return json.dumps(s,ensure_ascii=False)
for name,rows in FILES.items():
    lines=['# Local snapshot, 2026-11-26. Generated by scripts/export-shortcut-snapshot.py', 'schema_version = 1','']
    for r in rows:
        lines += ['[[shortcuts]]']+[f'{k} = {q(r[k])}' for k in ['id','scope','keys','action','source']]+['enabled = true','']
    (OUT/(name+'.toml')).write_text('\n'.join(lines))
    tomllib.loads((OUT/(name+'.toml')).read_text())

md=['# 本机快捷键清单','', '扫描日期：2026-11-26。来自当前配置、已安装应用解析器和本机交互页面；不是网上通用键位表。','',
'## 范围与结论','',
'- niri 26.04：DMS 本机解析器解析 include 和重复覆盖后得到 133 条。`Mod` 按当前原生 niri 会话归一化为 `Super`。包括媒体键、亮度键和滚轮组合；它们是不同的输入类型。绑定存在不代表命令依赖或硬件可用。',
'- `Super+T`：主配置原为 Alacritty，后加载的 `~/.config/niri/dms/binds.kdl` 覆盖为 **Kitty**；只导出最终绑定。`Super+D` 调用 DMS 启动器。',
'- DMS 1.4.4：全局入口来自 niri 配置；启动器、剪贴板、通知、文件浏览器内部键位来自本机 QML。面板内键位只在相应界面和条件下适用，未假设存在默认全局入口。当前 `clipboardEnterToPaste=false`，所以 Enter 复制、Shift+Enter 粘贴。未穷举设置页、锁屏等所有控件的通用 Qt 导航键。',
'- kitty 0.47.1：使用官方本机解析器加载 kitty.conf 与 include 后导出 79 条最终键盘映射。当前没有自定义 map；已区分序列与替代按键，保留数字小键盘键。部分 Shell 集成、透明度操作仍有运行条件。',
'- Vim 9.2（patch 1–1302）：显式加载 ~/.vimrc，读取运行时 maplist()；排除不可直接按出的 `<Plug>` 目标。LSP 条目另以 User lsp_buffer_enabled 事件装载验证，实际仍须相应缓冲区启用 LSP。附带明确标为内置常用的命令参考，未声称穷举 Vim 全部原生命令或 netrw 的所有局部映射。workspace.vim.disabled 与注释中的备用映射未算作启用。未找到 nvim 可执行文件。',
'- Codex CLI 0.172.0：逐页读取本机 `/keymap` 的全部 159 个动作，0 个自定义、6 个未绑定。153 个已绑定动作按替代键拆为多条记录，另收录 ? 页的输入前缀等提示。各组仅在相应界面/模式适用。Vim 组属于 Codex 输入框 Vim 模式，与独立 Vim 应用不同。',
'- 扫描使用独立、未发送模型请求的 Codex 交互进程，只浏览帮助和键位页，退出后关闭；没有更改 Codex 信任或键位设置。默认 ? 页在空闲时将 Tab 标为 Send message，/keymap 的底层动作名则为 Queue；保留底层名称，避免丢失运行中排队语义。',
'- 本机条目采用独立用户目录覆盖，不写入项目内置默认目录。v1 暂不自动检测 Vim 模式、LSP 状态或 DMS 面板上下文，条件保留在动作说明里；用 `--tool` 显式选择。','',
'## 数量','', '| 文件 | 可加载记录数 |','| --- | ---: |']
for name,rows in FILES.items():md.append(f'| [{name}.toml](shortcuts/{name}.toml) | {len(rows)} |')
md+=['',f'合计 {sum(map(len,FILES.values()))} 条可加载记录。Codex 替代键按独立记录计数；多段 keys 数组仍表示依次按键，不表示替代键。','',
'## 存放与使用','',
'本目录 local/ 已被 Git 忽略，包含本机配置路径与扫描快照。`raw/` 保留结构化来源证据；`shortcuts/` 是 WhyNoMe v1 TOML。导出脚本只转换已采集的快照，不会自动重新采集 Codex TUI。','',
'用户加载位置为 `~/.config/whynome/shortcuts/`。DMS 各面板用 tool:dms-launcher / tool:dms-clipboard / tool:dms-notifications / tool:dms-files。Vim 用 tool:vim，Codex 用 tool:codex。','',
'```sh','cargo run -- list --app kitty --prefix Ctrl+Shift','cargo run -- list --app kitty --tool vim','cargo run -- list --app kitty --tool codex','cargo run -- list --app kitty --tool dms-launcher','```','',
'## 需要注意的重叠','',
'- niri 与 DMS 中的 Super+T 是配置覆盖，不是两个同时生效的绑定。',
'- Ctrl+L 在 Vim 普通模式是向右切窗口，在 Codex Global 组是清屏；Ctrl+R 在 Codex 普通输入为历史搜索，在 Codex Vim normal 组为重做。必须结合工具和模式查看。',
'- Ctrl+Space 在 Vim 是全能补全，在 Codex transcript 是开始选择。终端或桌面可能拦截该键，未对每个终端编码进行实按验证。',
'- 同一输入在 Codex 不同组中可能含不同含义；例如 Enter 为 Submit，Editor 的 Insert Newline 也列出 Enter。实际由当前组件及事件优先级决定，不将它们合并。','',
'## Codex 未绑定动作','', '| 组 | 动作 |','| --- | --- |']
for b in UNBOUND:md.append('| '+b['group']+' | '+b['action']+' |')
def cell(v):return str(v).replace('|','\\|').replace('\n',' ')
for name,rows in FILES.items():
    md+=['', '## '+name,'','| 上下文 | 按键（归一化） | 动作 | 来源 |','| --- | --- | --- | --- |']
    for r in rows:md.append('| '+' | '.join(cell(v) for v in [r['category'],' → '.join(r['keys']),r['action'],r['source']])+' |')
(LOCAL/'shortcut-inventory.md').write_text('\n'.join(md)+'\n')
print(json.dumps({name:len(rows) for name,rows in FILES.items()},ensure_ascii=False))
print('total:',sum(map(len,FILES.values())))
