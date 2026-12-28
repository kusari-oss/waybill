"""Brace-matched `fn` spans of a Rust source file: [(ident, start_line, end_line)], 1-based."""
import re

FN = re.compile(r'\bfn\s+([A-Za-z_][A-Za-z0-9_]*)')

def strip(src):
    """Blank out comments, strings and char literals, keeping line structure."""
    out, i, n = [], 0, len(src)
    while i < n:
        c = src[i]
        if src.startswith('//', i):
            j = src.find('\n', i)
            j = n if j < 0 else j
            out.append(' ' * (j - i)); i = j
        elif src.startswith('/*', i):
            j = src.find('*/', i + 2); j = n if j < 0 else j + 2
            out.append(''.join(ch if ch == '\n' else ' ' for ch in src[i:j])); i = j
        elif c == 'r' and re.match(r'r#*"', src[i:i+10]) and (i == 0 or not (src[i-1].isalnum() or src[i-1] == '_')):
            m = re.match(r'r(#*)"', src[i:]); hashes = m.group(1)
            end = src.find('"' + hashes, i + len(m.group(0)))
            j = n if end < 0 else end + 1 + len(hashes)
            out.append(''.join(ch if ch == '\n' else ' ' for ch in src[i:j])); i = j
        elif c == '"':
            j = i + 1
            while j < n and src[j] != '"':
                j += 2 if src[j] == '\\' else 1
            j = min(j + 1, n)
            out.append(''.join(ch if ch == '\n' else ' ' for ch in src[i:j])); i = j
        elif c == "'" and re.match(r"'(\\.|[^\\'])'", src[i:i+4]):
            m = re.match(r"'(\\.|[^\\'])'", src[i:i+4]); out.append(' ' * len(m.group(0))); i += len(m.group(0))
        else:
            out.append(c); i += 1
    return ''.join(out)

def spans(src):
    s = strip(src)
    line_at = []
    ln = 1
    for ch in s:
        line_at.append(ln)
        if ch == '\n':
            ln += 1
    res = []
    for m in FN.finditer(s):
        j = m.end()
        # body starts at the first `{` before a `;` (a `;` first means no body)
        depth_paren = 0
        while j < len(s):
            ch = s[j]
            if ch in '([<':
                depth_paren += 1
            elif ch in ')]>':
                depth_paren -= 1
            elif ch == ';' and depth_paren <= 0:
                j = -1; break
            elif ch == '{' and depth_paren <= 0:
                break
            j += 1
        if j < 0 or j >= len(s):
            continue
        d, k = 0, j
        while k < len(s):
            if s[k] == '{': d += 1
            elif s[k] == '}':
                d -= 1
                if d == 0: break
            k += 1
        k = min(k, len(s) - 1)
        res.append((m.group(1), line_at[m.start()], line_at[k]))
    return res

def enclosing(sp, line):
    """Innermost fn span containing line, or None."""
    best = None
    for name, a, b in sp:
        if a <= line <= b and (best is None or (b - a) < (best[2] - best[1])):
            best = (name, a, b)
    return best

def test_mod_spans(src):
    """Line spans of `#[cfg(test)] mod x { ... }` blocks."""
    s = strip(src)
    line_at, ln = [], 1
    for ch in s:
        line_at.append(ln)
        if ch == '\n':
            ln += 1
    out = []
    for m in re.finditer(r'#\[cfg\(test\)\](?:\s*#\[[^\]]*\])*\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*\{', s):
        j = m.end() - 1; d = 0; k = j
        while k < len(s):
            if s[k] == '{': d += 1
            elif s[k] == '}':
                d -= 1
                if d == 0: break
            k += 1
        out.append((line_at[m.start()], line_at[min(k, len(s) - 1)]))
    return out
