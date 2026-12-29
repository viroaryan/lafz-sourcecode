"""Builds core/data/hinglish_lexicon.tsv (Devanagari word -> Roman spelling, flag e = English loanword).
Usage: python build_lexicon.py <dakshina dir> <aksharantar dir> <count_1w.txt>
Sources: Google Dakshina (CC BY-SA 4.0), AI4Bharat Aksharantar (CC BY 4.0 / CC0), Norvig web word counts (MIT)."""
import sys, json, re, collections, unicodedata, pathlib
dak, aks, cnt = map(pathlib.Path, sys.argv[1:4])
root = pathlib.Path(__file__).resolve().parent.parent
def nd(w):
    # one key per word: nukta dropped, chandrabindu -> anusvara, same as the app does before a lookup
    w = unicodedata.normalize("NFD", w).replace("\u093c", "")
    return unicodedata.normalize("NFC", w).replace("\u0901", "\u0902").replace("\u200d", "").replace("\u200c", "")
dev = re.compile(r"^[\u0900-\u0963\u0971-\u097f]+$"); rom = re.compile(r"^[a-z]+$")
eng = {}
for i, l in enumerate(open(cnt, encoding="utf8")):
    w = l.split("\t")[0]
    if i < 60000: eng[w] = i
CONS = {"क":"k","ख":"k","ग":"g","घ":"g","ङ":"n","च":"c","छ":"c","ज":"j","झ":"j","ञ":"n","ट":"t","ठ":"t","ड":"d","ढ":"d","ण":"n","त":"t","थ":"t","द":"d","ध":"d","न":"n","प":"p","फ":"f","ब":"b","भ":"b","म":"m","य":"","र":"r","ल":"l","व":"v","श":"s","ष":"s","स":"s","ह":"","ं":"n"}
def skd(w): return re.sub(r"(.)\1+", r"\1", "".join(CONS.get(c, "") for c in w))
def ske(w):
    s = w
    for a, b in (("tion","sn"),("sion","sn"),("ture","cr"),("tch","c"),("sch","sk"),("ch","c"),("sh","s"),("ph","f"),("gh","g"),("ck","k"),("th","t"),("wh","v"),("qu","kv"),("x","ks"),("dge","j")): s = s.replace(a, b)
    s = re.sub(r"c(?=[eiy])", "s", s); s = re.sub(r"g(?=[eiy])", "j", s)
    s = re.sub(r"[aeiouyh]", "", s).replace("w","v").replace("z","j").replace("q","k").replace("m","n")
    return re.sub(r"(.)\1+", r"\1", s)
def close(d, e): return dist(d, e) < 9
def dist(d, e):
    a, b = skd(d).replace("m","n").replace("g","j").replace("c","s").replace("k","s"), ske(e).replace("g","j").replace("c","s").replace("k","s")
    if a == b: return 0
    if abs(len(a)-len(b)) > 1 or min(len(a), len(b)) < 3: return 9
    p = list(range(len(b)+1))
    for i, x in enumerate(a, 1):
        q = p[0]; p[0] = i
        for j, y in enumerate(b, 1): q, p[j] = p[j], min(p[j]+1, p[j-1]+1, q+(x != y))
    return p[-1] if p[-1] <= 1 else 9
running = collections.defaultdict(collections.Counter)
for l in open(dak/"hi.romanized.rejoined.aligned.cased_nopunct.tsv", encoding="utf8"):
    p = l.rstrip("\n").split("\t")
    if len(p) >= 2 and dev.match(p[0]) and rom.match(p[1].lower()): running[nd(p[0])][p[1].lower()] += 1
lex = collections.defaultdict(collections.Counter)
for f in ("train", "dev", "test"):
    for l in open(dak/f"hi.translit.sampled.{f}.tsv", encoding="utf8"):
        p = l.rstrip("\n").split("\t")
        if len(p) == 3 and dev.match(p[0]) and rom.match(p[1]): lex[nd(p[0])][p[1]] += int(p[2])
loan = collections.defaultdict(set)
for f in ("hin_train.json", "hin_valid.json", "hin_test.json"):
    for l in open(aks/f, encoding="utf8"):
        d = json.loads(l); w, e = d["native word"], d["english word"].lower()
        if d["source"] != "IndicCorp" and e in eng and len(e) > 3 and dev.match(w) and close(w, e): loan[nd(w)].add(e)
def tidy(r, w):
    if r.endswith("iyan") and w.endswith("ियां"): return r
    r = re.sub(r"aa$", "a", r); r = re.sub(r"ee$", "i", r) if w.endswith("ी") else r
    return r
out = {}
for w in set(running) | set(lex) | set(loan):
    c = collections.Counter(running.get(w, {})); 
    for k, v in lex.get(w, {}).items(): c[k] += v
    # an English spelling people did type for it, or a mined pair that sounds the same
    e = [k for k in c if k in eng and len(k) > 3 and eng[k] < 40000 and close(w, k) and re.search(r"[cqxwfo]|ee|ea|tion|er$|ing|[^aeiou]e$|y$|or$|[bcdfgkpt][bcdfgklprt]", k) and c[k]*3 >= max(c.values())]
    n = sum(running.get(w, {}).values())
    if e: k = min(e, key=lambda k: (dist(w, k), -c[k], eng[k])); out[w] = (k, "e"); continue
    if w in loan and n < 2 and not (c and max(c.values()) >= 3): out[w] = (min(loan[w], key=lambda k: (dist(w, k), eng[k])), "e"); continue
    if c: k = max(c, key=lambda k: (c[k], -len(k))); out[w] = (tidy(k, w), "h")
core = {}
for f in ("hinglish_core.tsv", "loanwords_core.tsv"):
    p = root/"core/data"/f
    if p.exists():
        for l in open(p, encoding="utf8"):
            a = l.rstrip("\n").split("\t")
            if len(a) >= 2: core[nd(a[0])] = (a[1], "e" if f.startswith("loan") else "h")
out.update(core)
with open(root/"core/data/hinglish_lexicon.tsv", "w", encoding="utf8", newline="\n") as f:
    for w in sorted(out): f.write(f"{w}\t{out[w][0]}\t{out[w][1]}\n")
print(len(out), sum(v[1] == "e" for v in out.values()), "loanwords")
if len(sys.argv) > 4:
    for w in sys.argv[4].split(): print(w, out.get(nd(w)))
    import random; random.seed(1); print(random.sample([(k, v[0]) for k, v in out.items() if v[1] == "e"], 60))
