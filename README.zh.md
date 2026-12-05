# Nova

> **拥有 Python/Go 的简洁，怀揣 Rust/C++ 的速度雄心。**
>
> Nova 是一门命令式、块结构的编程语言，具备
> Python 风格的缩进、静态类型标注，以及一套小巧而聚焦的
> 特性集合。它用 Rust 实现，随附一个字节码虚拟机
> （快速路径）和一个树遍历解释器（参考
> 引擎），两者共享同一份运行时语义。

**语言:** [English](README.md) · [Русский](README.ru.md) · [简体中文](README.zh.md)

[![build](https://img.shields.io/badge/build-passing-brightgreen.svg)]()
[![license](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](./LICENSE)
[![version](https://img.shields.io/badge/version-0.1.0-orange.svg)]()
[![language](https://img.shields.io/badge/language-Rust%202021-93450a.svg)]()

---

## 目录

1. [什么是 Nova](#什么是-nova)
2. [为什么选择 Nova —— 设计目标](#为什么选择-nova--设计目标)
3. [特性](#特性)
4. [非特性 —— 这里没有的东西](#非特性--这里没有的东西)
5. [环境要求](#环境要求)
6. [安装与构建](#安装与构建)
7. [快速开始](#快速开始)
8. [语言基础](#语言基础)
9. [数据类型](#数据类型)
10. [运算符](#运算符)
11. [字符串](#字符串)
12. [列表](#列表)
13. [控制流](#控制流)
14. [函数](#函数)
15. [内置函数](#内置函数)
16. [错误处理哲学](#错误处理哲学)
17. [静态检查](#静态检查)
18. [命令行接口](#命令行接口)
19. [REPL 指南](#repl-指南)
20. [架构](#架构)
21. [示例集](#示例集)
22. [路线图](#路线图)
23. [常见问题](#常见问题)
24. [贡献](#贡献)
25. [许可证](#许可证)

---

## 什么是 Nova

Nova 是一门年轻的、命令式的、块结构编程语言。它
将 Python 的可读性 —— 基于缩进的代码块、精简的
关键字集合、小巧的核心 —— 与 Go 那样显式的、静态类型的
纪律，以及 Rust 与 C++ 的性能追求结合在一起。

这门语言围绕若干深思熟虑的选择而构建：

- **缩进即语法。** 代码块由恰好四个空格界定。
  没有花括号，也没有分号。制表符会被词法分析器拒绝。
- **类型只在必要之处显式。** 函数参数带有类型
  标注；变量标注是可选的，会从
  初始化表达式推断。这给了你 Go 式的清晰，又没有处处进行
  完整类型推断的繁琐。
- **两套引擎，一套语义。** 一个字节码编译器 + 栈式虚拟机是
  `nova run` 所使用的快速执行路径，而树遍历解释器
  是 REPL 所用的参考引擎。两者都运行在*同一份*
  共享的运行时语义（`src/value.rs` + `src/runtime.rs`）之上，因此无论
  由哪套引擎执行，程序都会打印逐字节相同的输出，并报告
  完全相同的诊断信息。
- **执行前先做静态检查。** `nova check`（以及
  `nova run` 内部的检查阶段）会报告它能在静态上证明的每一个问题 —— 一次性
  全部报出 —— 这样你就能批量修复错误，而不必
  逐个处理。

Nova 目前处于 MVP 阶段。这条流水线已经完整（词法分析器 →
语法分析器 → 静态检查器 → 引擎），CLI 和 REPL 都能工作，
[`examples/`](./examples) 中的示例程序也都能运行。目前还没有原生代码生成 ——
执行经由字节码虚拟机 —— 因此这门语言对一个
虚拟机而言算快，但尚未达到 Rust/C++ 的速度。`llvm` cargo 特性是为
后续阶段保留的。

---

## 为什么选择 Nova —— 设计目标

| 目标 | Nova 如何实现 |
| --- | --- |
| 可读性 | Python 风格的缩进（4 个空格）、极小的关键字集合、没有花括号、没有分号。 |
| 简洁性 | 只有五种值类型（`int`、`float`、`bool`、`string`、`list`），外加内部的 `none`。运算符集合很小。没有泛型、没有类、没有宏。 |
| 边界处的类型安全 | 函数参数和返回类型都有标注；检查器会验证实参个数以及初始化表达式/标注是否匹配。 |
| 性能雄心 | 用字节码虚拟机实现快速执行；原生代码生成（LLVM/Cranelift）已列入计划。整数溢出是运行时错误，而不是静默回绕。 |
| 可预测的语义 | 两个引擎共用同一个运行时模块（`src/runtime.rs`）。同一个操作不会有两种解释。 |
| 友好的错误 | 每条诊断都带有从 1 开始的 `line:column` 位置。运行时错误以 `runtime error: ` 为前缀。输出写入 stdout，诊断写入 stderr。 |
| 快速反馈 | `nova check` 只运行静态检查；`nova repl` 让你在持久化状态下进行试验。 |
| 诚实的范围 | 路线图列出了*尚未*实现的内容。没有隐藏或半成品式的特性。 |

---

## 特性

- **变量。** `spark`（可变）和 `core`（不可变）绑定，带有
  可选的类型标注和强制的初始化表达式。内层作用域可以
  遮蔽外层名称。
- **函数。** `craft` 声明，带有带类型的参数、可选的
  返回类型，以及用于返回值的 `yield`。递归可用。函数
  能看到自己的参数和全局变量，但永远看不到其调用者的
  局部变量。
- **控制流。** `when` / `otherwise when` / `otherwise` 条件语句、
  `while` 循环、`each ... in ...` 循环，以及 `stop` / `next` 循环
  控制。
- **输出。** `echo expression` 打印该值并跟一个换行符。
- **类型。** `int`（64 位）、`float`（64 位）、`bool`、`string`（Unicode），
  以及 `list`（一个共享的、可变的向量）。内部类型 `none` 是
  没有返回值的函数的结果。
- **列表。** 字面量 `[1, 2, 3]`、按索引读取 `xs[i]`、按索引写入
  `xs[i] = value`、`len` 以及 `push`。列表是引用值。
- **内置函数。** `range`（一个、两个或三个参数）、`len`，
  以及 `push`。同名的用户 `craft` 会遮蔽内置函数。
- **静态检查。** 一次性报告五项检查：循环外的
  `stop`/`next`、`craft` 之外的 `yield`、对可见
  `core` 的赋值、对同文件 `craft` 的实参个数错误，以及
  初始化表达式/标注类型不匹配。
- **两套可互换的引擎。** 字节码虚拟机（`nova run`）和树遍历
  解释器（REPL），共享同一份语义。
- **REPL。** 跨输入持久化的全局变量和函数、多行
  代码块、行编辑和历史记录。
- **CLI。** `nova run`、`nova check`、`nova repl` 以及 `nova --help`。
- **严格的缩进。** 每层恰好四个空格；制表符和其他
  缩进宽度都是错误。

---

## 非特性 —— 这里没有的东西

Nova 有意保持小巧。以下内容**没有**实现，诚实地
列出以便你了解可以期待什么：

- Map / 字典类型
- 文件 I/O、从 stdin 读取，或命令行参数
- 模块或导入（每个程序都是单个文件）
- 错误处理（`try`/`catch`/`throw`、`defer`、`panic`/`recover`）
- `match` / 模式匹配
- 闭包或一等函数（函数不能被传递或
  返回）
- 类、对象或接口
- `char`、`byte` 或 `enum` 类型
- 位运算符、`**`（幂），或 `//`（向下取整除法）
- 负列表索引或列表切片
- 包管理器、代码格式化器，或 LSP
- 原生代码生成（LLVM/Cranelift）—— 执行依托字节码

关于这些内容在计划中的位置，参见[路线图](#路线图)。

---

## 环境要求

- **Rust 工具链** —— 2021 版本或更新。从
  <https://rustup.rs/> 安装。
- 一个 C 链接器（大多数平台上 Rust 工具链会提供一个；在
  Windows 上，MSVC 或 GNU 工具链均可）。

除了 `cargo` 拉取的内容，Nova 没有其他系统依赖。构建
使用了这些 crate：`clap`（CLI）、`rustyline`（REPL 行
编辑）、`thiserror` 以及 `criterion`（dev、基准测试）。

---

## 安装与构建

克隆仓库并构建发布版二进制文件：

```sh
git clone https://github.com/aram44220/nova.git
cd nova
cargo build --release
```

二进制文件会写到 `target/release/nova`。你可以直接运行它：

```sh
./target/release/nova --help
```

或将它安装到你的 Cargo 二进制目录：

```sh
cargo install --path .
nova --help
```

### Windows / 西里尔路径注意事项

如果仓库所在路径包含非 ASCII 字符
（例如名称含西里尔字母的 OneDrive 文件夹），MSYS2/GNU 链接器
可能会失败并报出诸如 `cannot find ... .rcgu.o` 之类的错误。这是链接器
的局限，而非 Nova 的 bug。变通方法是把 `CARGO_TARGET_DIR`
指向一个 ASCII 路径：

```powershell
$env:CARGO_TARGET_DIR = "C:\nova-target"
cargo build --release
```

在 Windows 上，构建出的二进制文件将位于
`C:\nova-target\release\nova.exe`。

---

## 快速开始

创建一个名为 `hello.nova` 的文件：

```nova
// 最简单的 Nova 程序。
echo "Hello, Nova"
```

运行它：

```sh
nova run hello.nova
```

输出：

```text
Hello, Nova
```

不运行、只检查静态错误：

```sh
nova check hello.nova
```

启动交互式 REPL：

```sh
nova repl
```

```text
Nova REPL — type `exit` or press Ctrl-D to quit.
nova> echo 1 + 2
3
nova> exit
```

---

## 语言基础

### Hello world

整个程序就是一条打印字符串的语句：

```nova
echo "Hello, world"
```

`echo` 恰好接收一个表达式，对它求值，然后打印它并
跟一个换行符。字符串打印时**不**带两端的引号：

```nova
echo "Nova"
```

打印：

```text
Nova
```

数字、布尔值、列表以及特殊的 `none` 值会按你
从它们的源码形式所预期的那样打印：

```nova
echo 42
echo 3.5
echo true
echo [1, 2, 3]
echo 1 == 1
```

输出：

```text
42
3.5
true
[1, 2, 3]
true
```

### 注释

注释以 `//` 开始，一直到行尾。没有
块注释。

```nova
// 这是一条注释。
echo 1 + 2  // 语句之后的尾随注释
```

只包含一条注释（或只包含空白和一条注释）的行
不产生任何词法单元，因此它不会中断一个代码块：

```nova
when true
    echo "inside"
    // 代码块内只含注释的行没问题
    echo "still inside"
```

### 变量：`spark` 与 `core`

Nova 有两个绑定关键字：

- **`spark`** 声明一个**可变**变量。你之后可以重新赋值。
- **`core`** 声明一个**不可变**变量。重新赋值它是一个
  错误（当绑定可见时静态捕获，否则
  在运行时捕获）。

每个变量声明都需要一个初始化表达式；类型标注是
可选的。

```nova
spark name = "Nova"          // 可变，类型推断为 string
spark count int = 0          // 可变，显式为 int
core PI = 3.14               // 不可变，类型推断为 float
core greeting string = "hi"  // 不可变，显式为 string
```

重新给 `spark` 赋值没问题：

```nova
spark x = 1
x = x + 1
echo x
```

输出：

```text
2
```

重新给 `core` 赋值是一个错误：

```nova
core answer = 42
answer = 43
```

运行这段代码会产生：

```text
cannot assign to core variable 'answer' at 2:1
```

检查阶段也会捕获同样的错误（参见
[静态检查](#静态检查)）。

### 类型标注

类型标注放在名称和 `=` 之间：

```nova
spark n int = 5
spark f float = 1.5
spark ok bool = true
spark s string = "text"
spark xs list = [1, 2, 3]
```

如果存在标注，但初始化表达式具有不同的静态
已知类型，检查器会报告：

```nova
spark n int = 1.0
```

```text
'n' is declared as int but initialized with float at 1:11
```

当初始化表达式的类型在静态上未知时（例如，调用一个
没有返回标注的 `craft`），该检查会推迟到
运行时，在运行时相同的消息会以 `runtime error:` 的形式发出。

### 作用域与遮蔽

一个代码块（`when`、`while`、`each` 或 `craft` 体）会开启一个新的作用域。
在代码块内声明的变量只在该块内有效，并在
代码块结束时消失。内层声明会**遮蔽**同名的外层声明；
外层绑定保持不变。

```nova
spark x = 1
when true
    spark x = 10        // 在这个块内遮蔽外层的 x
    echo x
echo x                  // 外层的 x 仍然是 1
```

输出：

```text
10
1
```

循环体也有自己的作用域：

```nova
each i in range(2)
    spark doubled int = i * 2
    echo doubled
```

输出：

```text
0
2
```

`craft` 体有自己的作用域规则（参见
[函数 —— 作用域规则](#作用域规则)）。

---

## 数据类型

Nova 有五种值类型，外加内部的 `none`。

| 类型 | 描述 | 字面量示例 |
| --- | --- | --- |
| `int` | 64 位有符号整数（`i64`） | `42`、`-7`、`0` |
| `float` | 64 位浮点数（`f64`） | `3.14`、`0.5`、`-2.0` |
| `bool` | 布尔值 | `true`、`false` |
| `string` | Unicode 字符串 | `"Nova"`、`"нова"` |
| `list` | 共享的、可变的值向量 | `[1, 2, 3]`、`[]` |
| `none` | 没有返回值的函数的结果 | （没有字面量） |

### `int`

整数是 64 位有符号值。整数运算：

```nova
echo 7 + 3     // 10
echo 7 - 3     // 4
echo 7 * 3     // 21
echo 7 / 2     // 3  （向零截断）
echo 7 % 3     // 1  （余数）
```

向零截断意味着结果朝零取整，而不是朝
负无穷取整：

```nova
echo -7 / 2    // -3
echo 7 / -2    // -3
echo -7 % 3    // -1  （符号跟随被除数）
```

`%`（取余）仅对 `int` 有定义。对浮点数使用它会是
运行时错误。

整数溢出是运行时错误（Nova 不会静默回绕）：

```nova
echo 9223372036854775807 + 1
```

```text
runtime error: integer overflow at 1:6
```

### `float`

浮点数是 64 位 IEEE-754 双精度数。浮点运算保留小数
部分。整数值的浮点数打印时带 `.0` 后缀，以便它们
与整数保持区分：

```nova
echo 7.0 / 2.0    // 3.5
echo 1.5 + 2.5    // 4.0
echo 6.0 / 2.0    // 3.0  （不是 "3"）
```

浮点字面量**必须**在小数点两侧都有数字：
`0.5` 合法，但 `.5` 和 `1.` 会被词法分析器拒绝。

### `bool`

布尔值就是 `true` 和 `false`。它们由比较运算符和
逻辑运算符产生，并被 `when`/`while` 条件以及 `and` /
`or` / `not` 消费：

```nova
echo 1 < 2          // true
echo true and false // false
echo not true       // false
```

`when` 条件必须是 `bool`；传入任何其他类型都是运行时
错误：

```nova
when 1
    echo "no"
```

```text
runtime error: when condition must be bool, found int at 1:6
```

### `string`

字符串是 Unicode 字符的序列。完整细节参见专门的
[字符串](#字符串)一节。快速示例：

```nova
echo "Hello, " + "Nova"   // Hello, Nova
echo len("нова")          // 4
```

### `list`

列表是有序的、可变的值集合。完整细节参见专门的
[列表](#列表)一节。快速示例：

```nova
spark xs = [1, 2, 3]
echo xs[0]       // 1
push(xs, 4)
echo len(xs)     // 4
```

### `none`

`none` 是函数到达其函数体末尾而没有 `yield` 时产生的值，
或是 `push`（它原地修改）产生的值。它不是你能标注的
类型，也没有字面量 —— 你无法在源码中写 `none`。它会出现在输出中：

```nova
craft greet()
    echo "hi"
echo greet()
```

输出：

```text
hi
none
```

`push` 返回 `none`：

```nova
spark xs = []
echo push(xs, 1)
```

输出：

```text
none
```

---

## 运算符

### 算术

| 运算符 | 含义 | 适用于 |
| --- | --- | --- |
| `+` | 加法 | `int`、`float`、`string`（拼接） |
| `-` | 减法 | `int`、`float` |
| `*` | 乘法 | `int`、`float` |
| `/` | 除法 | `int`、`float` |
| `%` | 取余 | 仅 `int` |

所有算术运算符都是左结合的。`*`、`/`、`%` 的结合
比 `+`、`-` 更紧。

混合 `int` 和 `float` 会产生 `float`：

```nova
echo 3 + 0.5    // 3.5
echo 3 * 1.5    // 4.5
echo 3.0 - 1    // 2.0
```

`int / int` 返回 `int`（向零截断）；`float / float`
返回 `float`。除以零（整数或浮点）是运行时错误。

一元 `-` 对数字取负：

```nova
echo -5        // -5
echo -2.5      // -2.5
echo -(3 + 4)  // -7
```

对非数字取负是运行时错误：

```nova
echo -"a"
```

```text
runtime error: cannot negate string at 1:6
```

### 比较

| 运算符 | 含义 |
| --- | --- |
| `==` | 等于 |
| `!=` | 不等于 |
| `<` | 小于 |
| `>` | 大于 |
| `<=` | 小于或等于 |
| `>=` | 大于或等于 |

比较**不能**链式使用。用括号来组合：

```nova
spark x = 5
when (x > 0) and (x < 10)
    echo "in range"
```

尝试链式使用是解析错误：

```nova
spark x = 0 < 5 < 10
```

```text
comparison operators cannot be chained; add parentheses at 1:17
```

`int` 和 `float` 可以按数值比较：

```nova
echo 1 < 1.5     // true
echo 2.0 == 2    // true
echo 3 >= 3.0    // true
```

比较不相关类型的值是运行时错误：

```nova
echo 1 == "a"
```

```text
runtime error: cannot compare int with string at 1:6
```

列表可以用 `==` 和 `!=` 比较（按深层内容），但**不能**
用 `<`、`>`、`<=`、`>=`。参见[列表 —— 相等性](#相等性)。

字符串按 Unicode 标量值进行字典序比较：

```nova
echo "abc" < "abd"   // true
echo "a" < "ab"      // true
```

### 逻辑

| 运算符 | 含义 | 操作数 |
| --- | --- | --- |
| `and` | 短路合取 | 两者都必须是 `bool` |
| `or` | 短路析取 | 两者都必须是 `bool` |
| `not` | 前缀取反 | 操作数必须是 `bool` |

`and` 只在左侧为 `true` 时才求值其右操作数。`or`
只在左侧为 `false` 时才求值其右操作数。这种短路
行为意味着失败的右操作数永远不会被求值：

```nova
echo false and (1 / 0 == 0)   // false —— 没有除以零
echo true or (1 / 0 == 0)     // true
```

`and`/`or` 的两个操作数都必须是 `bool`：

```nova
echo 1 and true
```

```text
runtime error: operand of 'and' must be bool, found int at 1:6
```

`not` 是一个前缀运算符。它的结合比比较松，但比 `and` 紧：

```nova
echo not (1 == 2)   // true
echo not true       // false
echo not not true   // true
```

`not` 不能作为算术运算符的操作数；`1 + not a`
是解析错误。

### 字符串运算符

`+` 拼接字符串。比较运算符按字典序比较
字符串：

```nova
echo "ab" + "cd"      // abcd
echo "abc" < "abd"    // true
echo "abc" == "abc"   // true
```

把字符串与数字相加是运行时错误：

```nova
echo "a" + 1
```

```text
runtime error: cannot apply '+' to string and int at 1:8
```

### 优先级

从最低到最高的结合力：

| 优先级 | 运算符 | 结合性 |
| --- | --- | --- |
| 1（最低） | `or` | 左 |
| 2 | `and` | 左 |
| 3 | `==` `!=` `<` `>` `<=` `>=` | 非结合（不能链式） |
| 4 | `+` `-` | 左 |
| 5 | `*` `/` `%` | 左 |
| 6 | 一元 `-` | 前缀 |
| 7（最高） | 调用 `f(...)`、索引 `a[i]` | 后缀 |

`not` 位于比较和 `and` 之间：它的结合比 `and` 紧，但
比比较运算符松。示例：

```nova
1 + 2 * 3            // 7       （先乘法）
(1 + 2) * 3          // 9
a == b and c < d or e   // ((a == b) and (c < d)) or e
not a == b           // not (a == b)
not a and b          // (not a) and b
-a * b               // (-a) * b
f(1) + g(2)          // 调用结合最紧
xs[0] + ys[1]        // 索引结合最紧
```

---

## 字符串

字符串字面量用双引号括起来。它们可以包含任何
Unicode 字符，但不能包含原始换行或原始制表符（改用 `\n` 和 `\t`）。

```nova
echo "Hello, Nova"
echo "нова"
```

### 转义序列

只识别以下四种转义序列；任何其他反斜杠
序列都是词法错误。

| 转义 | 产生 |
| --- | --- |
| `\n` | 换行 |
| `\t` | 制表符 |
| `\"` | 双引号 |
| `\\` | 反斜杠 |

```nova
echo "line1\nline2"
echo "tab\there"
echo "quote: \"hi\""
echo "backslash: \\"
```

未知的转义会被拒绝：

```nova
echo "a\qb"
```

```text
unknown escape sequence '\q' at 1:4
```

字符串字面量内部的原始换行会让它成为未终止的：

```nova
echo "a
b"
```

```text
unterminated string literal at 1:6
```

### 拼接

`+` 拼接两个字符串：

```nova
spark who = "Nova"
echo "Hello, " + who
```

输出：

```text
Hello, Nova
```

你可以通过反复拼接来构建更长的字符串（没有
字符串插值）：

```nova
echo "a" + "b" + "c"
```

### 比较

字符串按 Unicode 标量值进行字典序比较：

```nova
echo "apple" < "banana"   // true
echo "abc" == "abc"       // true
echo "a" != "b"           // true
```

### `len`

`len` 返回字符串中 Unicode 字符（标量值）的数量，
作为一个 `int`：

```nova
echo len("Nova")    // 4
echo len("нова")    // 4
echo len("")        // 0
```

### 遍历字符

`each` 遍历字符串的 Unicode 字符。每个字符是
一个单字符字符串：

```nova
each c in "но"
    echo c
```

输出：

```text
н
о
```

这使得逐字符处理文本很容易：

```nova
spark count int = 0
each c in "hello"
    when c == "l"
        count = count + 1
echo count
```

输出：

```text
2
```

---

## 列表

列表是有序的、可变的值集合。它们是引用
值：把一个列表赋给另一个变量**不会**复制它。

### 字面量

列表字面量是方括号内以逗号分隔的表达式
序列。**不能有尾随逗号**。

```nova
spark numbers = [3, 1, 4, 1, 5]
spark empty = []
spark mixed = ["a", 1, true]
spark nested = [[1, 2], [3, 4]]
```

尾随逗号是解析错误：

```nova
spark xs = [1, 2,]
```

```text
expected an expression, found ']' at 1:18
```

### 索引（读取）

用 `xs[i]` 读取一个元素。索引从零开始，且必须是 `int`：

```nova
spark xs = [10, 20, 30]
echo xs[0]   // 10
echo xs[2]   // 30
```

越界索引、负索引和非 int 索引都是运行时
错误：

```nova
echo xs[5]
```

```text
runtime error: list index 5 is out of range (length 3) at 1:8
```

```nova
echo xs[-1]
```

```text
runtime error: list index -1 is out of range (length 3) at 1:8
```

```nova
echo xs["a"]
```

```text
runtime error: list index must be int, found string at 1:8
```

只有 `list` 可以被索引。索引任何其他类型都是错误。

### 索引（写入）

用 `xs[i] = value` 写入一个元素。目标必须是一个裸名称（不是
一个一般表达式）：

```nova
spark xs = [1, 2, 3]
xs[0] = 9
echo xs
```

输出：

```text
[9, 2, 3]
```

索引的检查方式与读取相同。

你可以修改 `core` 绑定的列表的元素，因为 `core` 保护的是
绑定（变量不能被重新赋值），但列表本身
仍然可变：

```nova
core xs = [1, 2, 3]
xs[0] = 9        // OK：修改的是列表，不是绑定
echo xs          // [9, 2, 3]
```

你**不能**做的是重新赋值 `xs` 本身：

```nova
core xs = [1, 2]
xs = [3, 4]      // error
```

### `len`

`len` 返回列表中的元素数量：

```nova
spark xs = [3, 1, 4, 1, 5]
echo len(xs)     // 5
echo len([])     // 0
```

### `push`

`push(list, value)` 将 `value` **原地**追加到列表，并返回
`none`：

```nova
spark xs = [1, 2]
push(xs, 3)
push(xs, 4)
echo xs          // [1, 2, 3, 4]
```

第一个参数必须是列表：

```nova
push(1, 2)
```

```text
runtime error: push() expects a list as its first argument, found int at 1:1
```

### 引用语义

列表是一个引用（共享的、可变的）值。把一个列表变量
赋给另一个变量会让两个名称都指向**同一个**列表；通过其中一个
所做的修改会通过另一个可见：

```nova
spark xs = [1, 2]
spark ys = xs
push(ys, 3)
echo xs          // [1, 2, 3]
echo ys          // [1, 2, 3]
```

同样，索引写入也会传播：

```nova
spark a = [1, 2]
spark b = a
b[0] = 99
echo a           // [99, 2]
```

没有内置的复制操作。要复制一个列表，你必须逐元素
构建一个新的：

```nova
spark original = [1, 2, 3]
spark copy = []
each v in original
    push(copy, v)
copy[0] = 99
echo original    // [1, 2, 3]
echo copy        // [99, 2, 3]
```

（这可行是因为 `each` 可以遍历列表 —— 每次迭代把
`v` 绑定到下一个元素。）

### 嵌套列表

列表可以包含其他列表。索引链对读取可用：

```nova
spark grid = [[1, 2], [3, 4]]
echo grid[1][1]   // 4
```

### 相等性

`==` 和 `!=` 按**深层内容**比较列表：

```nova
echo [1, 2] == [1, 2]   // true
echo [1, 2] == [2, 1]   // false
echo [1, 2] != [1, 2]   // false
```

两个内容相同的不同列表对象是相等的：

```nova
spark a = [1, 2]
spark b = [1, 2]
echo a == b      // true
```

排序运算符 `<`、`>`、`<=`、`>=` 拒绝列表：

```nova
echo [1] < [2]
```

```text
runtime error: cannot compare list with list at 1:8
```

### 遍历列表

`each` 遍历列表的元素：

```nova
spark sum int = 0
each n in [1, 2, 3, 4]
    sum = sum + n
echo sum
```

输出：

```text
10
```

---

## 控制流

### `when` / `otherwise when` / `otherwise`

条件语句使用 `when`、`otherwise when` 和 `otherwise`。**没有**
`else` 关键字：

```nova
spark score int = 85
when score >= 90
    echo "A"
otherwise when score >= 80
    echo "B"
otherwise when score >= 70
    echo "C"
otherwise
    echo "F"
```

输出：

```text
B
```

`otherwise` 分支是可选的。`when` 可以单独存在：

```nova
spark x = 5
when x > 0
    echo "positive"
```

条件必须是 `bool`。恰好有一个分支的函数体会运行。

### `while`

`while cond` 只要 `cond` 求值为 `true` 就重复其函数体：

```nova
spark i int = 0
while i < 3
    echo i
    i = i + 1
```

输出：

```text
0
1
2
```

条件在每次迭代之前检查，因此条件初始为 `false`
的 `while` 永远不会运行。

### `each` + `range`

`each name in iterable` 对每个项运行一次函数体，把 `name` 绑定到
当前项。循环变量在每次迭代中都是其自身作用域里的一个
新绑定。

`range` 是产生整数序列的内置方式，它**只能**
作为 `each` 的 iterable 使用（在其他地方使用 `range` 是运行时
错误）。它有三种形式：

| 形式 | 产生 |
| --- | --- |
| `range(n)` | `0, 1, …, n-1` |
| `range(start, end)` | `start, start+1, …, end-1` |
| `range(start, end, step)` | `start, start+step, …` 在低于 `end` 时（step 可以为负） |

`step` 不能为零，所有参数都必须是 `int`。

单参数形式：

```nova
each i in range(4)
    echo i
```

输出：

```text
0
1
2
3
```

双参数形式：

```nova
each i in range(2, 5)
    echo i
```

输出：

```text
2
3
4
```

带正 step 的三参数形式：

```nova
each i in range(0, 10, 3)
    echo i
```

输出：

```text
0
3
6
9
```

带负 step 的三参数形式向下计数：

```nova
each i in range(5, 0, -2)
    echo i
```

输出：

```text
5
3
1
```

`range(0, 3, 0)` 会被拒绝：

```text
runtime error: range() step cannot be zero
```

你也可以用 `each` 遍历字符串（字符）或列表（元素）：

```nova
each c in "abc"
    echo c

each n in [10, 20, 30]
    echo n
```

### `stop` 与 `next`

`stop` 立即退出最内层循环。`next` 跳过当前
迭代的其余部分并继续下一次。

```nova
spark i int = 0
while i < 10
    i = i + 1
    when i % 2 == 0
        next
    when i > 7
        stop
    echo i
```

输出：

```text
1
3
5
7
```

在任何循环之外的 `stop` 和 `next` 都是错误（由
`nova check` 静态捕获，否则在运行时捕获）：

```nova
stop
```

```text
stop outside of a loop at 1:1
```

---

## 函数

函数用 `craft` 声明。它们接收带类型的参数，可以
声明返回类型，并用 `yield` 返回值。

### 声明

```nova
craft name(param1 type1, param2 type2, ...) rettype
    body
```

- 参数列表以逗号分隔。
- **每个参数都需要一个类型标注。**
- 返回类型标注是可选的；当函数没有返回值，或你不想
  标注时，就省略它。
- 函数体是一个缩进的代码块。
- `yield expression` 返回该表达式的值。

一个简单的函数：

```nova
craft double(n int) int
    yield n * 2

echo double(21)
```

输出：

```text
42
```

一个没有返回类型的函数：

```nova
craft greet(name string)
    echo "Hello, " + name

greet("Nova")
```

输出：

```text
Hello, Nova
```

### 返回值：`yield`

`yield expression` 对该表达式求值并从函数中返回它。
函数体的执行在到达的第一个 `yield` 处停止：

```nova
craft absolute(n int) int
    when n < 0
        yield -n
    yield n

echo absolute(-5)   // 5
echo absolute(5)    // 5
```

到达函数体末尾而没有 `yield` 的函数返回
`none`：

```nova
craft noop()
    spark x = 1

echo noop()
```

输出：

```text
none
```

`craft` 之外的 `yield` 是错误（静态和运行时）：

```nova
yield 1
```

```text
yield outside of a craft at 1:1
```

### 参数

参数对标量类型（`int`、`float`、`bool`、
`string`）按值传递，对 `list` 按引用传递（因为列表是引用值
—— 修改一个列表参数对调用者可见）。

参数类型在静态和运行时都会检查。实参
个数错误会由检查器针对同文件中声明的函数报告；
实参类型错误在运行时报告。

```nova
craft add(a int, b int) int
    yield a + b

echo add(2, 3)      // 5
echo add(2, 3.0)    // runtime error: argument 'b' of 'add' expects int, found float
```

### 递归

函数可以调用自身：

```nova
craft fib(n int) int
    when n < 2
        yield n
    yield fib(n - 1) + fib(n - 2)

spark i int = 0
while i < 10
    echo fib(i)
    i = i + 1
```

输出：

```text
0
1
1
2
3
5
8
13
21
34
```

函数也可以调用文件中稍后声明的函数，因为所有
顶层 `craft` 声明都会在执行开始前注册。

### 作用域规则

`craft` 体可以看到：

- 它自己的参数，
- **全局变量**（顶层 `spark` 和 `core` 变量以及其他
  `craft` 声明），
- 在它自己函数体内声明的变量。

它**看不到**其调用者的局部变量：

```nova
core base int = 10
craft add(x int) int
    yield x + base      // base 是全局变量 —— 可见

echo add(5)             // 15
```

```nova
craft f() int
    yield hidden        // hidden 是 g 的局部变量 —— 不可见

craft g() int
    spark hidden int = 1
    yield f()

echo g()
```

```text
runtime error: unknown name 'hidden' at 2:11
```

这是有意为之：函数相对于调用者的局部变量是纯粹的，
这让推理更容易。

### 从循环内部返回

函数内循环中的 `yield` 会退出循环和函数，
返回被 yield 的值：

```nova
craft first_even() int
    each n in range(10)
        when n % 2 == 0
            yield n
    yield -1

echo first_even()
```

输出：

```text
0
```

---

## 内置函数

Nova 提供三个内置函数：`range`、`len` 和 `push`。同名的用户
`craft` 会遮蔽内置函数。

### `range`

`range` 产生一个整数等差数列。它**只能**
作为 `each` 的 iterable 使用；在任何其他地方使用它（例如作为
`echo` 的参数）都是运行时错误。

| 形式 | 结果 |
| --- | --- |
| `range(n)` | `0, 1, …, n-1` |
| `range(start, end)` | `start, start+1, …, end-1` |
| `range(start, end, step)` | `start, start+step, …` 在低于 `end` 时（若 step 为负则高于） |

规则：

- 所有参数都必须是 `int`。
- `step` 不能为 `0`。
- 正 step 时，在 `current < end` 期间产生值。
- 负 step 时，在 `current > end` 期间产生值。

```nova
each i in range(3)          // 0, 1, 2
each i in range(1, 4)       // 1, 2, 3
each i in range(0, 6, 2)    // 0, 2, 4
each i in range(5, 0, -1)   // 5, 4, 3, 2, 1
```

在 `each` 之外使用 `range`：

```nova
echo range(3)
```

```text
runtime error: 'range' can only be used as the iterable of 'each' at 1:6
```

### `len`

`len(x)` 以 `int` 返回 `x` 的长度：

- 对 `list`，是元素数量；
- 对 `string`，是 Unicode 字符数量。

```nova
echo len([1, 2, 3])    // 3
echo len("Nova")       // 4
echo len([])           // 0
echo len("")           // 0
```

对任何其他类型使用 `len` 都是运行时错误：

```nova
echo len(42)
```

```text
runtime error: len() expects a list or string, found int at 1:5
```

### `push`

`push(list, value)` 原地将 `value` 追加到 `list` 并返回 `none`。
第一个参数必须是列表。

```nova
spark xs = [1, 2]
push(xs, 3)
echo xs            // [1, 2, 3]
```

因为列表是引用值，通过任何对该列表的引用进行 push
都会通过所有引用可见（参见[列表 —— 引用
语义](#引用语义)）。

### 遮蔽内置函数

名为 `len`、`push` 或 `range` 的用户 `craft` 优先于同名的
内置函数：

```nova
craft len(x string) int
    yield 99

echo len("anything")
```

输出：

```text
99
```

---

## 错误处理哲学

Nova 没有异常、`try`/`catch` 或结果类型。相反，
错误会作为诊断报告，然后程序终止。这使
语言保持小巧且可预测：每个操作要么成功，要么
以清晰的消息停止程序。

### 消息格式

每个错误都打印为：

```text
<message> at <line>:<col>
```

`line` 和 `col` 从 1 开始，指向导致
问题的词法单元。例如：

```text
cannot assign to core variable 'x' at 2:1
runtime error: division by zero at 1:6
```

### 运行时错误

程序运行期间发现的错误以
`runtime error: ` 为前缀。示例：

- `runtime error: division by zero`
- `runtime error: integer overflow`
- `runtime error: unknown name 'x'`
- `runtime error: list index 5 is out of range (length 3)`
- `runtime error: cannot apply '+' to string and int`

### 退出码

- `nova run <file>` 成功时以退出码 **0** 退出，任何
  错误（词法、解析、静态检查或运行时）时以 **1** 退出。
- `nova check <file>` 如果程序通过
  静态检查，则以退出码 **0** 退出，否则以 **1** 退出。

### 流

- 程序输出（来自 `echo`）写入 **stdout**。
- 诊断信息（错误）写入 **stderr**。

这使得把 `nova run` 的输出通过管道传给另一个程序很安全：

```sh
nova run program.nova | wc -l
```

### 静态错误与运行时错误

静态检查器在执行之前运行，并报告它能证明的
一切。检查器无法证明的任何内容（例如，一个
没有返回标注的 `craft` 返回的类型）会留给运行时，运行时
会用具体值重复这些检查。因此一个通过了
`nova check` 的程序在运行时仍可能失败 —— 例如，因为除以
零或越界的列表索引。

---

## 静态检查

`nova check <file>` 解析程序并运行静态检查器
而不执行它。检查器会在单次遍历中报告它找到的**所有**错误，
而不是在第一个错误处停止。这让你能一次
修复一批问题。

这五项检查是：

| # | 检查 | 示例错误 |
| --- | --- | --- |
| 1 | 循环外的 `stop` | `stop outside of a loop at 1:1` |
| 2 | 循环外的 `next` | `next outside of a loop at 1:1` |
| 3 | `craft` 之外的 `yield` | `yield outside of a craft at 1:1` |
| 4 | 对可见 `core` 的赋值 | `cannot assign to core variable 'x' at 2:1` |
| 5 | 同文件 `craft` 的实参个数错误 | `function 'add' expects 2 argument(s), found 1 at 3:6` |
| 6 | 初始化表达式类型与其标注不匹配 | `'x' is declared as int but initialized with float at 1:11` |

> 注意：如果把初始化表达式/标注不匹配单独计算，实际上有六项
> 检查；上面的列表为了清晰对它们进行了编号。

### “一次性报告所有错误”

一个有多个违规的程序会报告每一个：

```nova
stop
yield 1
next
```

```text
stop outside of a loop at 1:1
yield outside of a craft at 2:1
next outside of a loop at 3:1
```

### 检查器不捕获的内容

检查器只报告它能在静态上证明的内容。它**不**：

- 运行程序，
- 跟踪值（只跟踪类型，而且只在已知时），
- 在调用点检查实参**类型**（只检查个数），
- 检查列表索引边界，
- 检测除以零或整数溢出，
- 检查 `when`/`while` 条件是否为 `bool`（那是运行时的），
- 根据返回标注验证 `yield` 返回的类型。

所有这些都在运行时检查。

### 对 `core` 的赋值

对静态可见的 `core` 变量赋值会被报告：

```nova
core x = 1
x = 2
```

```text
cannot assign to core variable 'x' at 2:1
```

这也适用于嵌套代码块和 `craft` 内部：

```nova
core x = 1
when true
    x = 2
```

```text
cannot assign to core variable 'x' at 3:5
```

与某个 `core` 全局变量同名的参数会遮蔽它，因此对该参数
赋值是允许的：

```nova
core x = 1
craft f(x int) int
    x = 2
    yield x
```

### 实参个数错误

对于同一文件中声明的 `craft`，检查器会验证每次
调用都有正确数量的实参：

```nova
craft add(a int, b int) int
    yield a + b

echo add(1)
```

```text
function 'add' expects 2 argument(s), found 1 at 3:6
```

即使调用出现在声明之前也能工作，因为
检查器会先收集所有函数签名：

```nova
echo f()
craft f(a int) int
    yield a
```

```text
function 'f' expects 1 argument(s), found 0 at 1:6
```

对未知名称（内置函数或只在运行时才知道的名称）的调用会留给
运行时。

### 初始化表达式/标注不匹配

当类型标注和一个静态已知的初始化表达式类型
同时存在且不同时，检查器会报告：

```nova
spark x int = 1.0
```

```text
'x' is declared as int but initialized with float at 1:11
```

```nova
spark s bool = "hi"
```

```text
's' is declared as bool but initialized with string at 1:12
```

```nova
spark xs list = 1
```

```text
'xs' is declared as list but initialized with int at 1:17
```

当初始化表达式类型在静态上未知时（例如，调用一个
没有返回标注的 `craft`），该检查会推迟到运行时。

---

## 命令行接口

`nova` 二进制文件提供这些子命令：

| 命令 | 描述 |
| --- | --- |
| `nova run <file>` | 解析、静态检查并执行一个文件。 |
| `nova check <file>` | 解析并运行静态检查；不执行。 |
| `nova repl` | 启动交互式 REPL。 |
| `nova --help` | 打印帮助并退出。 |

没有子命令时，`nova` 打印帮助并以退出码 0 退出。

### `nova run <file>`

运行一个 Nova 程序。成功时退出 `0`，任何错误时退出 `1`。

```sh
nova run examples/hello.nova
```

### `nova check <file>`

运行静态检查而不执行。如果干净则退出 `0`，如果任何
检查（或解析）失败则退出 `1`。

```sh
nova check examples/hello.nova
```

### `nova repl`

启动交互式 REPL。参见 [REPL 指南](#repl-指南)。

### `nova --help`

打印用法信息。

---

## REPL 指南

REPL 让你以交互方式试验 Nova。用以下命令启动它：

```sh
nova repl
```

它打印一行横幅（写入 stderr，因此通过管道进行的会话只在 stdout
上看到程序输出）：

```text
Nova REPL — type `exit` or press Ctrl-D to quit.
nova>
```

### 持久化状态

全局变量和 `craft` 声明跨输入持久化。你可以在一行里定义一个
函数，之后再调用它：

```text
nova> craft double(n int) int
    yield n * 2

nova> echo double(21)
42
```

### 多行代码块

以 `:` 结尾的行会开始一个多行代码块。REPL 会切换到
续行提示符（`...> `）并持续读取，直到你输入一个空
行，此时整个代码块会被提交：

```text
nova> craft fib(n int) int
...>     when n < 2
...>         yield n
...>     yield fib(n - 1) + fib(n - 2)
...>
nova> echo fib(10)
55
```

### 退出

- 输入 `exit`（单独一行）然后按 Enter。
- 或按 **Ctrl-D**。

### 取消输入

按 **Ctrl-C** 舍弃当前输入（包括任何部分完成的
多行代码块）并返回一个全新的提示符。会话继续。

### REPL 中的错误

错误会被打印，且**不会**结束会话。你可以继续输入：

```text
nova> echo 1 / 0
runtime error: division by zero at 1:6
nova>
```

---

## 架构

Nova 的执行流水线是一个经典的编译器前端，后面接
两个可互换的后端之一。

### 流水线

```text
source text
    │
    ▼
┌──────────┐    tokens    ┌──────────┐    AST     ┌──────────┐
│  lexer   │ ───────────► │  parser  │ ─────────► │  static  │
│ (manual) │              │ (Pratt + │            │ checker  │
│          │              │   rec.   │            │          │
└──────────┘              │ descent) │            └────┬─────┘
                          └──────────┘                 │
                                                       │ errors?
                                                       ▼
                                          ┌────────────────────────┐
                                          │       execute          │
                                          │  ┌──────────────────┐  │
                                          │  │ compiler → VM    │  │  ← nova run
                                          │  │   (bytecode)     │  │
                                          │  └──────────────────┘  │
                                          │  ┌──────────────────┐  │
                                          │  │ tree-walking     │  │  ← nova repl
                                          │  │ interpreter      │  │
                                          │  └──────────────────┘  │
                                          └────────────┬───────────┘
                                                       │
                                                       ▼
                                                  output / errors
```

### 组件

| 组件 | 位置 | 职责 |
| --- | --- | --- |
| 词法分析器 | `src/lexer/` | 将源码切分为词法单元，处理缩进，拒绝制表符。 |
| 语法分析器 | `src/parser/` | 用 Pratt 表达式解析器和递归下降语句构建 AST。 |
| 检查器 | `src/check.rs` | 运行五/六项静态检查，一次性报告所有错误。 |
| 值 | `src/value.rs` | `Value` 类型（`int`、`float`、`bool`、`string`、`list`、`none`）及其 `Display`。 |
| 运行时 | `src/runtime.rs` | 共享语义：算术、比较、索引、`len`、`push`、`range`、诊断。 |
| 解释器 | `src/interp/` | 树遍历求值器（参考引擎；由 REPL 使用）。 |
| 编译器 | `src/compiler/` | 将 AST 编译为字节码。 |
| 虚拟机 | `src/vm/` | 运行字节码的栈式虚拟机（由 `nova run` 使用）。 |
| REPL | `src/repl.rs` | 带持久化状态和多行输入的交互式循环。 |
| CLI | `src/main.rs` | 通过 `clap` 实现的 `run` / `check` / `repl` 子命令。 |

### 两套引擎，一套语义

关键的设计决定是**两个**引擎都运行在相同的
`src/runtime.rs` 和 `src/value.rs` 模块之上。这意味着：

- 给定的程序在两套引擎下产生逐字节相同的输出。
- 给定的程序在两套引擎下报告相同的诊断信息（相同的消息、相同的
  位置）。
- 对于 `+`、`/`、`==`、索引等操作的含义，有且仅有一个
  定义。

字节码虚拟机更快，因为它把 AST 一次性编译为扁平的
指令，而不是为每一步重新遍历 AST。
树遍历解释器是参考实现，也是
REPL 所使用的（这样全局变量/函数能自然持久化）。

### 尚无原生代码生成

执行依托字节码，而非机器码。`llvm` cargo 特性存在，
但它是空的，为后续阶段保留。

---

## 示例集

下面每个示例都是一个完整、可运行的 Nova 程序，带有其预期的
输出。

### 1. Hello

```nova
// 最简单的 Nova 程序。
echo "Hello, Nova"
```

```text
Hello, Nova
```

### 2. 斐波那契（递归）

```nova
// 递归斐波那契：前十个数字。

craft fib(n int) int
    when n < 2
        yield n
    yield fib(n - 1) + fib(n - 2)

spark i int = 0
while i < 10
    echo fib(i)
    i = i + 1
```

```text
0
1
1
2
3
5
8
13
21
34
```

### 3. 区间求和

```nova
// 使用 each 和 range 求 1 到 10 的整数之和。

spark total int = 0
each n in range(1, 11)
    total = total + n
echo total
```

```text
55
```

### 4. 列表统计

```nova
// 计算一个数字列表的长度、总和与平均值。

spark numbers = [3, 1, 4, 1, 5, 9, 2, 6]

spark length int = len(numbers)
spark sum int = 0
each n in numbers
    sum = sum + n

spark average float = sum / length

echo length
echo sum
echo average
```

```text
8
31
3.875
```

### 5. FizzBuzz

```nova
// 经典的 FizzBuzz，1 到 15。

each n in range(1, 16)
    when n % 15 == 0
        echo "FizzBuzz"
    otherwise when n % 3 == 0
        echo "Fizz"
    otherwise when n % 5 == 0
        echo "Buzz"
    otherwise
        echo n
```

```text
1
2
Fizz
4
Buzz
Fizz
7
8
Fizz
Buzz
11
Fizz
13
14
FizzBuzz
```

### 6. 嵌套列表与引用语义

```nova
// 构建一个小矩阵，修改它，并观察引用别名。

spark grid = [[1, 2], [3, 4]]
echo grid[0][0]
echo grid[1][1]

// 修改一个元素。
grid[0][0] = 99
echo grid

// 别名：alias 和 grid 共享同一个行列表。
spark alias = grid
alias[1][1] = 100
echo grid
```

```text
1
4
[[99, 2], [3, 4]]
[[99, 2], [3, 100]]
```

### 7. 作用域与遮蔽

```nova
// 演示块作用域、遮蔽以及 craft 作用域规则。

spark x int = 1

when true
    spark x int = 2        // 在这个块内遮蔽外层的 x
    echo x

echo x                      // 外层的 x 不变

craft readGlobal() int
    yield x                 // 看到全局的 x

echo readGlobal()
```

```text
2
1
1
```

### 8. 统计字符串中的字符

```nova
// 统计每个元音在一个字符串中出现的次数。

spark text string = "the quick brown fox"

spark a int = 0
spark e int = 0
spark i int = 0
spark o int = 0
spark u int = 0

each c in text
    when c == "a"
        a = a + 1
    otherwise when c == "e"
        e = e + 1
    otherwise when c == "i"
        i = i + 1
    otherwise when c == "o"
        o = o + 1
    otherwise when c == "u"
        u = u + 1

echo a
echo e
echo i
echo o
echo u
```

```text
0
1
1
1
1
```

---

## 语法速查

整个语言的一份紧凑备忘单。

### 声明

| 构造 | 语法 |
| --- | --- |
| 可变变量 | `spark name [type] = value` |
| 不可变变量 | `core name [type] = value` |
| 函数 | `craft name(param type, ...) [rettype]` + 缩进的函数体 |
| 返回值 | `yield expression` |

### 语句

| 构造 | 语法 |
| --- | --- |
| 打印 | `echo expression` |
| 赋值 | `name = expression` |
| 索引赋值 | `name[index] = expression` |
| 条件 | `when cond` / `otherwise when cond` / `otherwise` |
| While 循环 | `while cond` |
| For-each 循环 | `each name in iterable` |
| 跳出循环 | `stop` |
| 继续循环 | `next` |
| 为副作用调用 | `name(args)` |

### 表达式

| 构造 | 语法 |
| --- | --- |
| 整数字面量 | `42`、`-7` |
| 浮点字面量 | `3.14`、`0.5` |
| 字符串字面量 | `"text"`、`"\n"` |
| 布尔字面量 | `true`、`false` |
| 列表字面量 | `[1, 2, 3]`、`[]` |
| 变量 | `name` |
| 算术 | `+ - * / %` |
| 比较 | `== != < > <= >=` |
| 逻辑 | `and or not` |
| 一元负号 | `-value` |
| 调用 | `name(args)` |
| 索引 | `value[index]` |
| 分组 | `(expression)` |

### 类型名（标注）

`int`、`float`、`bool`、`string`、`list`。

### 关键字

保留字的完整集合：

```text
spark  core  craft  yield  when  otherwise  each  in
while  stop  next  echo  true  false  and  or  not
```

`int`、`float`、`bool`、`string` 和 `list` 是类型名（只在标注位置
被识别），不是通用关键字。

---

## 常见错误

一份会绊倒新手的错误清单，附有解释。

### 1. 用 `else` 而不是 `otherwise`

Nova 没有 `else`。用 `otherwise`（和 `otherwise when`）：

```nova
when x > 0
    echo "positive"
otherwise
    echo "non-positive"
```

使用 `else` 会给出：`expected 'otherwise', found identifier 'else'`。

### 2. 链式比较

`a < b < c` 非法。用 `and`：

```nova
when (a < b) and (b < c)
    echo "in order"
```

### 3. 忘记初始化表达式

每个 `spark`/`core` 声明都需要一个初始化表达式：

```nova
spark x        // error: expected '=', found end of line
spark x = 0    // OK
```

### 4. 声明函数参数时没有类型

参数需要一个类型标注：

```nova
craft f(a)        // error
craft f(a int)    // OK
```

### 5. 使用制表符或错误的缩进

代码块使用恰好四个空格。制表符和两空格缩进会被拒绝：

```nova
when true
    echo "OK"     // 4 spaces —— OK

when true
  echo "bad"      // 2 spaces —— error
```

### 6. 列表中的尾随逗号

```nova
spark xs = [1, 2,]   // error
spark xs = [1, 2]    // OK
```

### 7. 在 `each` 之外使用 `range`

```nova
echo range(3)        // error: 'range' can only be used as the iterable of 'each'
each i in range(3)   // OK
    echo i
```

### 8. 负列表索引

```nova
echo xs[-1]          // runtime error: list index -1 is out of range
```

### 9. 以为 `int / int` 是浮点

`7 / 2` 是 `3`（int），不是 `3.5`。如果你想要浮点
结果，就使用一个浮点操作数：

```nova
echo 7 / 2        // 3
echo 7.0 / 2      // 3.5
echo 7 / 2.0      // 3.5
```

### 10. 忘记列表是引用值

```nova
spark a = [1, 2]
spark b = a
push(b, 3)
echo a            // [1, 2, 3] —— a 和 b 共享同一个列表
```

### 11. 在函数之外使用 `yield`

`yield` 只能出现在 `craft` 体内。

### 12. 在循环之外使用 `stop`/`next`

`stop` 和 `next` 只能出现在 `while` 或 `each` 体内。

---

## 边界情况与语义说明

这一节收集容易被忽略的细微行为。

### 整数除法向零截断

```nova
echo 7 / 2       // 3
echo -7 / 2      // -3  （不是 -4）
echo 7 / -2      // -3
echo -7 / -2     // 3
```

### 取余符号跟随被除数

```nova
echo 7 % 3       // 1
echo -7 % 3      // -1
echo 7 % -3      // 1
echo -7 % -3     // -1
```

### `%` 仅限整数

```nova
echo 5.0 % 2.0
```

```text
runtime error: '%' is not defined for float
```

### 整数值浮点数打印带 `.0`

```nova
echo 6.0 / 2.0   // 3.0  （不是 "3"）
echo 2.0 * 2.0   // 4.0
```

### `none` 没有字面量

你无法在源码中写 `none`。它只作为没有返回值
的函数或 `push` 的输出出现。

### `and`/`or` 要求 bool 操作数

```nova
echo 1 and true
```

```text
runtime error: operand of 'and' must be bool, found int
```

与许多语言不同，Nova 不把非零整数或非空
字符串视为真。只有 `true` 为真。

### `not` 不能作为算术操作数

```nova
spark x = 1 + not true    // 解析错误
```

`not` 是一个低优先级的前缀运算符，只能出现在
期望比较或更松表达式的地方。使用括号：

```nova
spark x = 1 + (not true)  // 运行时仍然是类型错误，但能解析
```

实际上，`1 + false` 也是类型错误（`+` 不接受 bool）。
重点是，当 `not` 用在算术表达式内部时，必须加括号。

### 字符串拼接不是算术

`"a" + 1` 是类型错误，不是 `"a1"`。手动转换（目前还没有
内置的 `to_string`）。

### 对列表使用 `each` 得到元素，而非索引

```nova
each n in [10, 20, 30]
    echo n
```

```text
10
20
30
```

### `push` 返回 `none`

```nova
spark xs = []
spark result = push(xs, 1)
echo result     // none
echo xs         // [1]
```

### 索引赋值的目标必须是裸名称

```nova
xs[0] = 1       // OK
f(x)[0] = 1     // 解析错误 —— 只有裸名称才能通过索引被赋值
```

### `core` 列表的元素仍然可变

```nova
core xs = [1, 2]
xs[0] = 9       // OK：修改的是列表，不是绑定
xs = [3, 4]     // error：不能重新赋值一个 core 绑定
```

### 空 range 形式

`range(0)` 不产生任何值（区间 `0..-1` 是空的）：

```nova
each i in range(0)
    echo i
// 什么都不打印
```

`range(3, 3)` 也不产生任何值。

---

## 路线图

Nova 的路线图分为三个时间范围。这些目前都
尚未实现。

### 下一步（近期）

- Map / 字典类型
- 从 stdin 读取和基础文件 I/O
- 命令行参数访问
- 负列表索引和列表切片
- 一个标准的 `craft` 库（字符串/列表辅助函数）
- `**`（幂）和 `//`（向下取整除法）运算符
- 位运算符（`&`、`|`、`^`、`~`、`<<`、`>>`）

### 稍后

- 模块与导入
- 错误处理（`try`/`catch`/`throw`、`defer`）
- `char` 和 `byte` 类型
- `enum` 类型
- `match` / 模式匹配
- 闭包和一等函数
- 一个代码格式化器
- 一个语言服务器（LSP）

### 远期

- 类、对象和接口
- 一个包管理器
- 在 `llvm` cargo 特性背后的原生代码生成（LLVM 或 Cranelift）
- 泛型
- 并发原语

---

## 常见问题

**问：为什么用缩进而不是花括号？**
答：缩进已经是大多数代码的视觉结构。把它变成
语法消除了花括号的冗余以及它们引发的风格争论。
Nova 把宽度固定为恰好四个空格以避免歧义。

**问：为什么我不能像 `a < b < c` 那样链式比较？**
答：链式比较隐藏了中间操作数的角色，并使
语法和类型检查器复杂化。Nova 要求你显式表达：
`(a < b) and (b < c)`。

**问：为什么 `int / int` 是截断除法而不是向下取整除法？**
答：向零截断与 C、Go 和 Rust 对有符号
整数的 `/` 一致。它是意外性最小的默认行为。向下取整除法运算符
（`//`）在路线图上。

**问：为什么没有负列表索引？**
答：MVP 让索引保持简单，并避免 Python 风格的 `xs[-1]`
约定。负索引是越界的。切片在路线图上。

**问：为什么函数不是一等的？**
答：一等函数（闭包）需要捕获环境，并
使运行时模型复杂化。Nova 专注于可以递归并
相互调用的顶层 `craft` 声明。闭包计划在
稍后。

**问：为什么 `range` 只能在 `each` 内工作？**
答：range 不是一个你能存储、打印或传递的值 —— 它是一种
迭代协议。把它限制在 `each` 内让类型系统保持小巧
（没有“range”类型），语义保持清晰。

**问：`spark` 和 `core` 有什么区别？**
答：`spark` 绑定可变；`core` 绑定不可变。重新赋值
一个 `core` 是错误。两者使用相同的作用域规则。注意，一个
绑定到列表的 `core` 仍然允许你修改列表的元素 —— `core`
保护的是绑定，而非被引用的对象。

**问：为什么 `echo` 打印字符串时没有引号？**
答：`echo` 用于输出，而非序列化。如果字符串带引号，
打印一句话就会产生 `"Hello, world"` 而不是
`Hello, world`。列表打印其元素时字符串周围不带引号
也是同样的原因。

**问：我如何从用户那里读取输入？**
答：目前还不能。从 stdin 读取在路线图上。如今，Nova 程序
是纯粹的：它们不接受输入，并通过 `echo` 产生输出。

**问：我如何处理错误？**
答：在异常的意义上，你不能。如果一个操作失败（除以
零、越界索引、错误类型），程序会以一个清晰的
`runtime error:` 消息停止。这对 MVP 是有意为之；一个
`try`/`catch` 机制在路线图上。

**问：为什么没有 `else` 关键字？**
答：Nova 使用 `otherwise` 和 `otherwise when` 以求清晰。`else` 是一个
近似保留字：在期望 `otherwise` 的地方使用它会产生一个
有用的解析错误：`expected 'otherwise', found identifier 'else'`。

**问：Nova 快吗？**
答：对一个字节码虚拟机而言，是的 —— 它比树遍历
解释器快得多。它尚未达到原生（Rust/C++）速度，因为
没有原生代码生成。`llvm` 特性为此保留。

**问：我可以用制表符缩进吗？**
答：不行。制表符会被词法分析器拒绝，报出 `tab characters are not
allowed, use 4 spaces`。每层使用恰好四个空格。

**问：如果我混合 `int` 和 `float` 会怎样？**
答：结果是 `float`。`3 + 0.5` 是 `3.5`。`3 * 2.0` 是 `6.0`。
例外是 `/`：`int / int` 保持 `int`（截断），而任何
浮点操作数都会使它变成 `float`。

**问：我如何复制一个列表？**
答：没有内置的复制。通过遍历构建一个新列表：

```nova
spark original = [1, 2, 3]
spark copy = []
each v in original
    push(copy, v)
```

---

## 贡献

Nova 是一个开源项目。欢迎贡献。

- **报告 bug**：开一个 issue，附上最小复现：源
  文件、你运行的命令以及完整输出。
- **提议特性**：开一个 issue，描述用例以及它为何
  契合 Nova 的理念。
- **提交代码**：通过 pull request。在开 PR 之前，确保：
  - `cargo build` 成功。
  - `cargo test` 通过。
  - `cargo fmt`（如果配置了格式化器）已应用。
  - 新行为有测试。

### 项目结构

```text
src/
  lexer/        tokenizer (hand-written)
  parser/       Pratt expression parser + recursive-descent statements
  check.rs      static checker (all errors in one pass)
  value.rs      the Value type, shared by both engines
  runtime.rs    shared runtime semantics (arithmetic, diagnostics)
  interp/       tree-walking interpreter (reference engine; REPL)
  compiler/     AST → bytecode
  vm/           stack virtual machine (fast engine; nova run)
  lib.rs        shared pipeline: check_source / run_source / eval_in
  repl.rs       interactive REPL
  main.rs       CLI (clap): run / check / repl
examples/       sample .nova programs with .expected output
tests/          integration tests (including the examples)
benches/        criterion benchmarks (lexer)
docs/           specification, plan, decisions, open questions, progress
```

### 运行测试

```sh
cargo test
```

`tests/examples.rs` 中的集成测试会运行每一个
`examples/*.nova` 文件，并将其 stdout（以及对于失败的
示例，stderr）与检入的 `.expected`/`.expected_err` 文件进行比较。

### 添加一个示例

1. 编写 `examples/<name>.nova`。
2. 运行它：`cargo run -- run examples/<name>.nova`。
3. 将输出保存到 `examples/<name>.expected`。
4. 向 `tests/examples.rs` 添加相应的断言。

---

## 许可证

Nova 采用 **双许可证**：你可以选择 **MIT 许可证** 或 **Apache 2.0 许可证**
中的任意一种来使用、修改和分发本项目。这与 Rust 编程语言采用的双授权方式相同。

- [LICENSE-MIT](./LICENSE-MIT) — MIT 许可证完整文本。
- [LICENSE-APACHE](./LICENSE-APACHE) — Apache-2.0 许可证完整文本。
- [LICENSE](./LICENSE) — 一份统一、易读的双许可证总览，包含两份完整文本，以及
  一份通俗的「可以做 / 不可以做」说明。

本项目的 SPDX 标识符为 `MIT OR Apache-2.0`。

```text
Copyright (c) 2026 Nova Team

Licensed under the Apache License, Version 2.0 (the "License");
you may not use this file except in compliance with the License.
You may obtain a copy of the License at

    http://www.apache.org/licenses/LICENSE-2.0

Unless required by applicable law or agreed to in writing, software
distributed under the License is distributed on an "AS IS" BASIS,
WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
See the License for the specific language governing permissions and
limitations under the License.
```
