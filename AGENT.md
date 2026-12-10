

GDScript 约束：
- 禁止用字符串字面量做函数/信号动态调用，例如 `Callable(self, "method")`、`call_deferred("method")`、`node.call("method")`、`node.connect("signal", ...)`、`emit_signal("signal")`。
- 优先使用直接函数/信号引用，例如 `method.call_deferred()`、`node.signal.connect(method)`、`signal.emit(...)`。
- 如果某个节点需要调用具体方法或信号，优先把变量类型收紧到具体 `class_name`，不要用 `Node.call()`、`has_method()`、`has_signal()` 兜底。
- 不得使用 `+` 或 `+=` 做字符串拼接，必须用一次性模板格式化。
- 写GDScript的时候不要加入运行时资源关联检查，可以实现离线检查工具，例如用 Python 脚本。
- 提交前可运行 `python3 tools/check_gdscript_constraints.py` 做离线检查。
- 代码要精简，减少冗余，最大限度复用现有组件
