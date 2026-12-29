"""Builds the word lists of the keyboard:
  core/data/typing.tsv      language (e English, r Hindi in Roman letters, d Devanagari), word, how common (0-255), likely next words
  core/data/devanagari.tsv  Roman spelling, Devanagari word, how likely (or E: the spelling of an English word)
Usage: python -I build_words.py <dakshina dir> <aksharantar dir> <dir with en_us.txt en_50k.txt hi_sub.txt hin_tat.tsv>
Sources: AOSP English word list (Apache 2.0), FrequencyWords from OpenSubtitles (CC BY-SA 4.0), Tatoeba (CC BY 2.0),
Google Dakshina (CC BY-SA 4.0), AI4Bharat Aksharantar (CC BY 4.0 / CC0)."""
import sys, json, re, math, collections, unicodedata, pathlib
dak, aks, src = map(pathlib.Path, sys.argv[1:4])
root = pathlib.Path(__file__).resolve().parent.parent / "core/data"
C = collections.Counter
def nd(w):
    w = unicodedata.normalize("NFD", w).replace("\u093c", "")
    return unicodedata.normalize("NFC", w).replace("\u0901", "\u0902").replace("\u200d", "").replace("\u200c", "")
dev = re.compile(r"^[\u0900-\u0963\u0971-\u097f]+$"); rom = re.compile(r"^[a-z]+$")
split = re.compile(r"[\u0900-\u0963\u0971-\u097f]+|[।?!.,;:]")
def zipf(n, total): return math.log10((n + .5) / total * 1e9)
def rows(f): return [l.rstrip("\n").split("\t") for l in open(f, encoding="utf8")]

# ---- Hindi: how common each word is, how it is spelled, what follows it
raw = C()
for l in open(src/"hi_sub.txt", encoding="utf8"):
    w, _, n = l.strip().rpartition(" ")
    if dev.match(w): raw[w] += int(n)
sents = [r[2] for r in rows(src/"hin_tat.tsv") if len(r) > 2]
for f in ("dev", "test"): sents += open(dak/f"hi.romanized.rejoined.{f}.native.txt", encoding="utf8").read().split("\n")
pairs = collections.defaultdict(C)
for i, s in enumerate(sents):
    t = split.findall(s)
    for a in t:
        if dev.match(a): raw[a] += 1
    for a, b in zip(t, t[1:]):
        if dev.match(a) and dev.match(b) and 'टॉम' not in (a, b): pairs[nd(a)][nd(b)] += 1
running, sampled = collections.defaultdict(C), collections.defaultdict(C)
for p in rows(dak/"hi.romanized.rejoined.aligned.cased_nopunct.tsv"):
    if len(p) >= 2 and dev.match(p[0]) and rom.match(p[1].lower()): running[nd(p[0])][p[1].lower()] += 1
for f in ("train", "dev", "test"):
    for p in rows(dak/f"hi.translit.sampled.{f}.tsv"):
        if len(p) == 3 and dev.match(p[0]) and rom.match(p[1]): sampled[nd(p[0])][p[1]] += int(p[2])
lexicon = {}
for p in rows(root/"hinglish_lexicon.tsv"): lexicon[p[0]] = (p[1], p[2])
core = {nd(p[0]): p for p in rows(root/"hinglish_core.tsv") if len(p) > 1}
known = set(running) | set(sampled) | set(core)
freq, form = C(), collections.defaultdict(C)
for w, n in raw.items():
    k = nd(w)
    if len(k) > 1 or k in "वनये":
        freq[k] += n; form[k][w] += n * (1.6 if "\u0901" in w or "\u093c" in unicodedata.normalize("NFD", w) else 1)
freq = C({k: n for k, n in freq.items() if (n >= 1 and k in known) or n >= 6})
# misspellings, and words written without their dot: hindi_spelling.tsv has the right form
right = {}
for p in rows(root/"hindi_spelling.tsv"):
    if nd(p[0]) != nd(p[1]):
        freq[nd(p[1])] += freq.pop(nd(p[0]), 0)
    right[nd(p[1])] = p[1]
def spell(k):
    if k in right: return right[k]
    return core[k][0] if k in core else unicodedata.normalize("NFC", form[k].most_common(1)[0][0]) if form.get(k) else k
total = sum(freq.values())

# ---- Roman to Devanagari
CHAT = """nhi नहीं;nahi नहीं;nahin नहीं;nai नहीं;ni नहीं;h है;hai है;he है;hain हैं;hn हाँ;haa हाँ;haan हाँ;han हाँ;ha हाँ;hu हूँ;hun हूँ;hoon हूँ;hoo हूँ;ho हो;kr कर;kar कर;krna करना;krne करने;krni करनी;krta करता;krte करते;krti करती;krke करके;kro करो;kru करूँ;krunga करूँगा;krungi करूँगी;krdo कर दो;kardo कर दो;krdiya कर दिया;kardiya कर दिया;rha रहा;rhe रहे;rhi रही;raha रहा;rahe रहे;rahi रही;gya गया;gaya गया;gye गए;gaye गए;gae गए;gyi गई;gayi गई;gai गई;kyu क्यों;kyun क्यों;kyo क्यों;kyon क्यों;kyuki क्योंकि;kyunki क्योंकि;kyoki क्योंकि;kyonki क्योंकि;mai मैं;main मैं;mein में;me में;mene मैंने;maine मैंने;mera मेरा;meri मेरी;mere मेरे;mujhe मुझे;muje मुझे;mjhe मुझे;mujhse मुझसे;tujhe तुझे;tuje तुझे;tum तुम;tm तुम;tumhe तुम्हें;tumhara तुम्हारा;aap आप;ap आप;aapka आपका;apka आपका;aapko आपको;apko आपको;apne अपने;apna अपना;apni अपनी;acha अच्छा;accha अच्छा;achha अच्छा;achi अच्छी;acche अच्छे;ache अच्छे;thik ठीक;theek ठीक;tik ठीक;bhot बहुत;bohot बहुत;bahut बहुत;bht बहुत;boht बहुत;pta पता;pata पता;kya क्या;kia क्या;ky क्या;kaise कैसे;kese कैसे;kaisa कैसा;kaisi कैसी;kab कब;kahan कहाँ;kaha कहाँ;kha कहाँ;yahan यहाँ;yaha यहाँ;wahan वहाँ;waha वहाँ;vaha वहाँ;kaun कौन;kon कौन;kuch कुछ;kch कुछ;kuchh कुछ;sab सब;sb सब;abhi अभी;abi अभी;kal कल;kl कल;aaj आज;aj आज;phir फिर;fir फिर;lekin लेकिन;lkn लेकिन;magar मगर;par पर;pr पर;pe पे;or और;aur और;ur और;to तो;toh तो;bhi भी;bi भी;hi ही;ye ये;yeh यह;yah यह;wo वो;woh वो;vo वो;voh वो;wah वह;vah वह;us उस;is इस;use उसे;usse उससे;ise इसे;isse इससे;uska उसका;uski उसकी;uske उसके;iska इसका;iski इसकी;iske इसके;hum हम;ham हम;hame हमें;hume हमें;humein हमें;hamara हमारा;humara हमारा;ka का;ke के;ko को;se से;ne ने;tha था;the थे;thi थी;hua हुआ;hui हुई;hue हुए;huya हुआ;hoga होगा;hogi होगी;honge होंगे;hota होता;hoti होती;hote होते;hona होना;tak तक;tk तक;baat बात;bat बात;baad बाद;bad बाद;kaam काम;kam काम;ghar घर;ghr घर;bhai भाई;bhaiya भैया;yaar यार;yr यार;yar यार;nahi. नहीं;sahi सही;shi सही;matlab मतलब;mtlb मतलब;zyada ज़्यादा;jyada ज़्यादा;jada ज़्यादा;jaldi जल्दी;jldi जल्दी;thoda थोड़ा;thodi थोड़ी;thode थोड़े;chahiye चाहिए;chaiye चाहिए;chahie चाहिए;chiye चाहिए;dekho देखो;dekh देख;bolo बोलो;bol बोल;batao बताओ;btao बताओ;bta बता;bata बता;bataya बताया;lagta लगता;lgta लगता;milte मिलते;aana आना;ana आना;jana जाना;jaana जाना;jao जाओ;aao आओ;aaunga आऊँगा;aunga आऊँगा;aaungi आऊँगी;jaunga जाऊँगा;jaungi जाऊँगी;gaya. गया;diya दिया;dia दिया;liya लिया;lia लिया;kiya किया;kia. किया;kiye किए;liye लिए;lie. लिए;wala वाला;wali वाली;wale वाले;vala वाला;koi कोई;kisi किसी;kis किस;kiska किसका;jab जब;tab तब;agar अगर;agr अगर;warna वरना;varna वरना;isliye इसलिए;isiliye इसीलिए;taaki ताकि;taki ताकि;shayad शायद;sayad शायद;bilkul बिल्कुल;bilkool बिल्कुल;zaroor ज़रूर;jarur ज़रूर;jaroor ज़रूर;zarurat ज़रूरत;jarurat ज़रूरत;paisa पैसा;paise पैसे;pese पैसे;din दिन;raat रात;rat रात;subah सुबह;subha सुबह;shaam शाम;sham शाम;dopahar दोपहर;baje बजे;bje बजे;namaste नमस्ते;shukriya शुक्रिया;dhanyavad धन्यवाद;dhanyawad धन्यवाद;khana खाना;khaana खाना;pani पानी;paani पानी;log लोग;dost दोस्त;pyar प्यार;pyaar प्यार;sath साथ;saath साथ;andar अंदर;ander अंदर;bahar बाहर;upar ऊपर;uper ऊपर;niche नीचे;neeche नीचे;aage आगे;age. आगे;piche पीछे;peeche पीछे;waise वैसे;vaise वैसे;wese वैसे;jaisa जैसा;jaise जैसे;jese जैसे;aisa ऐसा;aise ऐसे;ese ऐसे;esa ऐसा;chal चल;chalo चलो;chlo चलो;chala चला;do दो;lo लो;le ले;de दे;ja जा;aa आ;ek एक;teen तीन;char चार;chaar चार;paanch पाँच;panch पाँच;sochta सोचता;samajh समझ;smjh समझ;samjha समझा;pehle पहले;pahle पहले;phle पहले;dusra दूसरा;doosra दूसरा;sirf सिर्फ़;srf सिर्फ़;itna इतना;kitna कितना;kitne कितने;utna उतना;naam नाम;nam नाम;ghanta घंटा;bajay बजाय;khud ख़ुद;alag अलग;bura बुरा;bada बड़ा;badi बड़ी;bade बड़े;chota छोटा;chhota छोटा;choti छोटी;naya नया;nayi नई;purana पुराना;ruko रुको;suno सुनो;sun सुन;haal हाल;hal हाल;ki की;kiu क्यों;hme हमें;unka उनका;unki उनकी;unke उनके;unko उनको;usko उसको;isko इसको;mko मुझको;mujhko मुझको;tera तेरा;teri तेरी;tere तेरे;tu तू;na ना;naa ना;ji जी;jee जी"""
cand = collections.defaultdict(C)
for k in known:
    r = running.get(k, C()) + sampled.get(k, C())
    if k in core and rom.match(core[k][1]): r[core[k][1]] += 3
    n = sum(r.values())
    for s, m in r.items():
        if m >= 2 or n <= 3: cand[s][k] += (freq.get(k, 0) + .3) * m / n
for e in CHAT.split(";"):
    r, w = e.strip().split(" ", 1)
    if r.endswith("."): continue
    # what people mean by it in a chat, whatever the counts say
    cand[r][w if ' ' in w else nd(w)] = max([*cand[r].values(), 1]) * 4 + freq.get(nd(w), 0) * .5
english = [p for p in open(src/"en_50k.txt", encoding="utf8").read().split("\n") if p]
eng = C({p.split()[0]: int(p.split()[1]) for p in english}); etotal = sum(eng.values())
loan = {}
for k, (r, kind) in lexicon.items():
    if kind == "e" and rom.match(r):
        n = freq.get(k, 0) + raw.get(k, 0)
        if r not in loan or n > loan[r][0]: loan[r] = (n, k)
for p in rows(root/"loanwords_core.tsv"):
    if len(p) > 1 and rom.match(p[1]) and p[1] not in loan: loan[p[1]] = (9, p[0])
with open(root/"devanagari.tsv", "w", encoding="utf8", newline="\n") as f:
    for r in sorted(cand):
        top = [(w, n) for w, n in cand[r].most_common(4)]
        for w, n in top:
            if n >= top[0][1] * .04: f.write(f"{r}\t{w if ' ' in w else spell(w)}\t{max(0, round(28 * zipf(n, total)))}\n")
    for r in sorted(loan): f.write(f"{r}\t{spell(loan[r][1])}\tE\n")

# ---- what the keyboard suggests
out = []
aosp, cur = {}, None
nexts = collections.defaultdict(list)
for l in open(src/"en_us.txt", encoding="utf8"):
    m = re.match(r"\s*(word|bigram)=([^,]+),f=(\d+)", l)
    if not m: continue
    if m[1] == "word":
        cur = m[2]; bad = "offensive" in l
        aosp[cur] = 0 if bad else int(m[3])
    elif len(nexts[cur]) < 6: nexts[cur].append(m[2])
ok = re.compile(r"^[A-Za-z][A-Za-z'-]*$")
low = C()
for w, f in aosp.items(): low[w.lower()] = max(low[w.lower()], f)
fit = [(low[w], zipf(n, etotal)) for w, n in eng.items() if low.get(w, 0) > 60]
mx = sum(a for a, _ in fit) / len(fit); my = sum(b for _, b in fit) / len(fit)
slope = sum((a - mx) * (b - my) for a, b in fit) / sum((a - mx) ** 2 for a, _ in fit)
E = {}
for w, f in aosp.items():
    if not ok.match(w) or len(w) > 24: continue
    z = 0 if f == 0 else max(.1, my + (f - mx) * slope)
    if f and w.lower() in eng: z = .35 * z + .65 * zipf(eng[w.lower()], etotal)
    if f and w != w.lower() and w.lower() in aosp and w != "I" and "'" not in w: z -= 1.2
    E[w] = z
keep = sorted((w for w in E if E[w] or w.lower() in eng), key=lambda w: -E[w])[:72000]
ks = set(keep)
for w in keep: out.append(("e", w, max(1, min(255, round(28 * E[w]))) if E[w] else 0, " ".join(n for n in nexts[w] if n in ks) if E[w] > 3 else ""))
def romanize(k):
    if k in core: return core[k][1], False
    if k in lexicon: return lexicon[k][0], lexicon[k][1] == "e"
    return None, False
R, best = C(), {}
top = [k for k, n in freq.most_common(45000)]
for k in top:
    r, e = romanize(k)
    if r and not e and rom.match(r): R[r] += freq[k]; best.setdefault(k, r)
nx = {}
for k in top:
    p = [(b, n) for b, n in pairs[k].most_common(12) if n >= 2 and b in freq]
    if k in best:
        q = []
        for b, n in p:
            if b in best and best[b] not in q: q.append(best[b])
        nx.setdefault(best[k], q[:5])
    out.append(("d", spell(k), min(255, max(1, round(28 * zipf(freq[k], total)))), " ".join(spell(b) for b, _ in p[:5])))
var = C()
for r, c in cand.items():
    if r not in R:
        n = sum(c.values())
        if n >= 1: var[r] = n
for r, n in R.items(): out.append(("r", r, min(255, max(1, round(28 * zipf(n, total)))), " ".join(nx.get(r, []))))
# other spellings: right to type, not offered
for r, n in var.most_common(30000): out.append(("v", r, 0, ""))
seen, lines = set(), []
for l, w, f, n in out:
    if (l, w) in seen: continue
    seen.add((l, w)); lines.append(f"{l}\t{w}\t{f}\t{n}".rstrip("\t"))
open(root/"typing.tsv", "w", encoding="utf8", newline="\n").write("\n".join(lines) + "\n")
print(C(l[0] for l in lines), len(cand), len(loan))
