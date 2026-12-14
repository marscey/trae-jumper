#!/usr/bin/env python3
"""把完整发版说明精简成更新弹窗用的条目式文本。

完整版（Release 描述）保留 Markdown 结构，精简版供 latest.json 的 notes 使用，
兼容尚未支持 Markdown 渲染的旧版本客户端（它们按纯文本展示）。
"""
import re
import sys


def simplify(md: str) -> str:
    out = []
    for raw in md.split("\n"):
        line = raw.rstrip()
        s = line.strip()
        # 「下载」章节之后是产物表格，弹窗不需要
        if re.match(r"^##\s*📦?\s*下载", s):
            break
        if not s:
            # 折叠连续空行
            if out and out[-1] != "":
                out.append("")
            continue
        # 跳过：一级标题、引用、分割线、表格
        if re.match(r"^#\s", s) or s.startswith(">") or re.match(r"^-{3,}$", s) or s.startswith("|"):
            continue
        # 去掉链接语法与加粗标记
        s = re.sub(r"\[([^\]]+)\]\([^)]*\)", r"\1", s)
        s = s.replace("**", "")
        if s.startswith("### "):
            out.append(s[4:])
        elif s.startswith("## "):
            out.append(s[3:])
        elif re.match(r"^([-*]|\d+\.)\s+", s):
            out.append("- " + re.sub(r"^([-*]|\d+\.)\s+", "", s))
        else:
            out.append(s)
    while out and out[-1] == "":
        out.pop()
    return "\n".join(out)


def main():
    src, dst = sys.argv[1], sys.argv[2]
    with open(src, encoding="utf-8") as fh:
        md = fh.read()
    text = simplify(md)
    with open(dst, "w", encoding="utf-8") as fh:
        fh.write(text + "\n")
    print(f"精简发版说明: {len(text.split(chr(10)))} 行 → {dst}")


if __name__ == "__main__":
    main()
