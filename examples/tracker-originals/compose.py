"""편집 가능한 두 신곡과 공용 악기 모음을 생성한다. 참고 XM은 입력으로 사용하지 않는다."""
from pathlib import Path
import json
from zipfile import ZipFile, ZipInfo, ZIP_STORED, ZIP_ZSTANDARD

from instruments import ROOT, instrument_bank

SLUGS = ("switchyard-at-dawn", "parallax-postcard")
SOURCE = "https://sources.debian.org/src/fluid-soundfont/3.1-6/debian/copyright/"
CREDITS = ("Original scores, arrangements and synthesized instruments: Baram InfoTech LLC. "
           "Licensed under MIT (licenses/Amigo-MIT.txt).\n"
           "Sampled percussion, clean guitar and organ: FluidR3 GM by Frank Wen and contributors, "
           "MIT (licenses/FluidR3.txt). Source: " + SOURCE + "\n")


class Score:
    def __init__(self, title, bpm, description, seats):
        self.title, self.bpm, self.description = title, bpm, description
        self.seats = seats
        self.notes = {lane: [] for lane in seats}
        self.sections = []

    def note(self, lane, beat, key, length, strength):
        self.notes[lane].append(dict(at=round(beat,4), key=key, len=round(length,4), strength=round(strength,4)))

    def drums(self, lane, bar, hits):
        key = {"kick":36,"hat":42,"openhat":46,"snare":38,"clap":39,"tom":45,"crash":49}[lane]
        for offset, velocity in hits:
            self.note(lane, bar*4+offset, key, .16, velocity)

    def mark(self, bar, title):
        self.sections.append(dict(title=title, beat=bar*4, seconds=bar*240/self.bpm))

    def phrase(self, lane, bar, notes, transpose=0, level=.85, echo=None):
        for t, pitch, length in notes:
            self.note(lane, bar*4+t, pitch+transpose, length, level if length>=.5 else level*.88)
            if echo and length>=.65:
                self.note(echo, bar*4+t+.75, pitch+transpose, min(.55,length), level*.64)


# 네 마디 주제 끝의 긴 음과 여백에 기타가 대답한다. 후반부는 같은 첫 음에서 위로 열린다.
RAIL_VERSE = [
    [(0.75,73,.43),(1.5,76,.7),(2.5,71,.29),(3,69,.8)],
    [(.25,68,.43),(.9,71,.31),(1.5,73,1.35),(3.25,68,.4)],
    [(0,69,1.25),(1.75,73,.4),(2.5,76,.71),(3.5,74,.35)],
    [(.5,73,.64),(1.5,69,.44),(2.25,66,1.4)],
]
RAIL_HOOK = [
    [(0,78,.9),(1.25,76,.35),(1.75,73,.93),(3,81,.66)],
    [(.5,80,.85),(1.75,76,.56),(2.75,71,.37),(3.25,73,.6)],
    [(0,78,.37),(.5,81,1.05),(1.75,78,.34),(2.25,76,1.35)],
    [(.25,74,.62),(1.25,73,.34),(1.75,69,.63),(2.75,73,.92)],
]
RAIL_CHORDS = [(42,(57,61,64,68)), (40,(56,59,61,66)),
               (38,(57,61,64,66)), (35,(54,57,61,64))]


def switchyard():
    s = Score("새벽의 분기선 · Switchyard at Dawn",126,
              "짧은 펄스와 당김음 베이스가 출발하고, 리본 리드와 기타가 서로의 빈 박에 답한다. "
              "중간에 드럼이 멎었다가 마지막 후렴에서 두 음형이 만난다.", {
        "rail":("rail",75,50),"glass":("glass",43,29),"ribbon":("ribbon",74,54),
        "answer":("ribbon",24,76),"guitar":("guitar",42,69),"cloud":("cloud",32,43),
        "kick":("kick",76,50),"snare":("snare",62,48),"hat":("hat",28,64),
        "openhat":("openhat",33,40),"tom":("tom",48,33),"crash":("crash",38,62)})
    for bar,title in [(0,"신호등"),(4,"출발"),(12,"첫 교차"),(20,"고가 선로"),(28,"새벽의 분기선"),
                      (36,"신호 대기"),(42,"다시 출발"),(50,"마지막 교차"),(58,"해 뜨는 역")]:
        s.mark(bar,title)
    for b in range(58):
        rest = 36<=b<42
        hook = 28<=b<36 or b>=50
        root,ch = RAIL_CHORDS[b%4]
        if rest:
            root,ch = [(38,(57,61,64,66)),(37,(56,59,61,64)),(35,(54,57,61,66))][(b-36)//2]
        if b>=8 or b%2==0:
            for pitch in ch[:3]:
                s.note("cloud",4*b+.04,pitch,3.5 if rest else 2.85,.48 if hook else .40)
        pulses = [0,.75,1.5,2.25,3,3.5] if b%2==0 else [0,.5,1.25,2,2.75,3.5]
        for i,t in enumerate(pulses):
            if rest and i not in (0,3): continue
            k = ch[(i+(b%3))%4]+12
            s.note("glass",4*b+t,k,.46 if rest else .17,.68 if i in (0,3) else .51)
        if b>=2:
            bass = [(0,0,.64),(.75,12,.19),(1.5,0,.37),(2.25,7,.43),(3,0,.22),(3.5,12,.32)]
            if b%2: bass = [(0,0,.85),(1.25,7,.21),(1.75,12,.4),(2.5,0,.55),(3.5,7,.28)]
            if rest: bass = [(0,0,2.2)] if b%2==0 else []
            for i,(t,k,l) in enumerate(bass):
                s.note("rail",4*b+t,root+k,l,.86 if i==0 else .70)
        if (12<=b<36 or b>=42):
            line = (RAIL_HOOK if hook else RAIL_VERSE)[b%4 if b<42 else (b-42)%4]
            s.phrase("ribbon",b,line,echo="answer",level=.86 if hook else .78)
        if 20<=b<36 or b>=46:
            for t,k in [(1,ch[2]+12),(2.75,ch[0]+12)] if b%2==0 else [(0,ch[1]+12),(2.5,ch[3]+12),(3.5,ch[2]+12)]:
                s.note("guitar",4*b+t+.025,k,.26,.67)
        if 4<=b and not rest:
            s.drums("kick",b,[(0,.94),(1.75,.73),(2.5,.83)] if b%2==0 else [(0,.93),(1.5,.76),(2,.86),(3.5,.61)])
            s.drums("snare",b,[(1.015,.82),(3.015,.90)]+([(2.76,.35)] if b%4==2 else []))
            s.drums("hat",b,[(i*.5+(.024 if i%2 else 0),(.47,.66,.42,.56)[i%4]) for i in range(8)])
            if b%2 or hook: s.drums("openhat",b,[(3.5,.62)])
        if b in (11,27,41,49,57):
            s.drums("tom",b,[(2.5,.61),(3,.74),(3.5,.84),(3.75,.52)])
        if b in (4,12,28,42,50): s.drums("crash",b,[(0,.76)])
    s.note("rail",232,42,2.4,.83)
    s.phrase("ribbon",58,[(0,73,.7),(.75,69,.55),(1.5,66,2.6)])
    for k in [54,57,61,68]: s.note("cloud",232,k,4.15,.49)
    s.drums("kick",58,[(0,.88)])
    return s


SPACE_A = [
    [(.5,69,1.35),(2.25,72,.62),(3.25,76,.38)],
    [(0,74,2.2),(2.75,69,.69)],
    [(.25,67,.60),(1.25,72,1.25),(3,74,.65)],
    [(0,71,1.05),(1.5,69,.55),(2.5,67,1.15)],
]
SPACE_B = [
    [(0,77,1.42),(1.75,76,.62),(2.75,81,.95)],
    [(.25,79,.64),(1.25,74,1.65),(3.25,72,.4)],
    [(0,76,.68),(1,79,.62),(2,83,1.32)],
    [(.25,81,.9),(1.5,76,.60),(2.5,74,1.32)],
]
SPACE_CHORDS = [(38,(53,57,60,64)),(34,(53,57,62,65)),(41,(52,57,60,67)),(36,(52,55,62,67))]


def parallax():
    s = Score("시차 엽서 · Parallax Postcard",140,
              "낮은 송신음에서 시작해 엇박 오르간과 넓은 패드가 합류한다. 무중력 간주를 거쳐 "
              "마지막에는 높은 비콘과 낮은 선율이 서로 다른 주기로 겹친다.",{
        "ion":("ion",76,50),"organ":("organ",41,37),"cloud":("cloud",38,54),
        "prism":("prism",72,47),"relay":("prism",28,77),"beacon":("beacon",43,68),
        "kick":("kick",76,50),"clap":("clap",64,54),"hat":("hat",27,34),
        "openhat":("openhat",37,65),"crash":("crash",39,71),"tom":("tom",44,29)})
    for b,name in [(0,"반송파"),(8,"도플러 이동"),(16,"응답"),(28,"근점 통과"),
                   (36,"무중력"),(44,"재진입"),(52,"쌍성"),(64,"수신 완료")]:
        s.mark(b,name)
    for b in range(64):
        root,ch = SPACE_CHORDS[(b//2)%4]
        bridge = 36<=b<44
        high = 28<=b<36 or b>=52
        if bridge: root,ch = [(43,(53,57,62,65)),(45,(55,59,62,65))][(b-36)//4]
        if b%2==0 or high:
            for i,k in enumerate(ch):
                s.note("cloud",4*b+i*.042,k,3.8 if high else 6.5,.55 if high else .49)
        if b<8 or bridge or b>=48:
            times = [(.5,2),(2.25,1),(3.5,3)] if b%2==0 else [(1,0),(2.75,2)]
            for t,i in times:
                s.note("beacon",4*b+t,ch[i]+(24 if b%4==3 else 12),.65 if bridge else .36,.62 if bridge else .51)
        if b>=4:
            if bridge: bass = [(0,0,2.65)] if b%2==0 else []
            elif b<8: bass = [(0,0,.33),(2.5,7,.27)]
            else: bass = [(.5,0,.34),(1.25,12,.20),(1.75,0,.20),(2.5,0,.36),(3.25,7,.18),(3.75,12,.18)]
            for t,k,l in bass:s.note("ion",4*b+t,root+k,l,.78 if k==0 else .61)
        if b>=8 and not bridge:
            for j,t in enumerate([.75,1.5,2.75,3.5] if b%2==0 else [.5,1.75,3.25]):
                for k in ch[1:]: s.note("organ",4*b+t,k,.15 if j%2 else .24,.55 if high else .47)
            s.drums("kick",b,[(float(i),(.92,.80,.85,.80)[i]) for i in range(4)])
            s.drums("clap",b,[(1.014,.78),(3.014,.85)])
            s.drums("openhat",b,[(i+.5,.54 if i%2 else .63) for i in range(4)])
            if b>=16:s.drums("hat",b,[(i/4,.34 if i%4 else .55) for i in range(16) if i%4!=2 and (i+b)%3])
        if 16<=b<36 or b>=44:
            line=(SPACE_B if high else SPACE_A)[b%4]
            s.phrase("prism",b,line,echo="relay",level=.88 if high else .77)
        elif bridge and b%2==0:
            s.phrase("prism",b,[(.75,ch[2]+12,2.65)],level=.55,echo="relay")
        if b in (7,15,27,43,51,63):s.drums("tom",b,[(2.75,.49),(3.25,.63),(3.5,.75),(3.75,.86)])
        if b in (8,16,28,44,52):s.drums("crash",b,[(0,.72)])
    s.note("ion",256,38,2.5,.72)
    for k in (53,57,60,64):s.note("cloud",256,k,5.6,.46)
    s.phrase("beacon",64,[(0,81,.62),(1.5,76,.68),(3.5,74,1.45)],level=.63)
    return s


def write_release(path, bank, score=None):
    # 두 AMM에는 각 곡에서 쓰인 악기만, AMI에는 합집합을 넣는다.
    ids = list(dict.fromkeys(v[0] for v in score.seats.values())) if score else list(bank)
    samples = [bank[i][0] for i in ids]
    patches = [bank[i][1] | dict(sample=j) for j,i in enumerate(ids)]
    manifest = dict(version=1, samples=samples, patches=patches)
    if score:
        tracks, initial = [], [{"Tempo":score.bpm}]
        for j,(lane,(ident,vol,pan)) in enumerate(score.seats.items()):
            name = bank[ident][1]["name"] + (" · 메아리" if lane in ("answer","relay") else "")
            tracks.append(dict(name=name, patch=ids.index(ident), volume=vol, mute=False,
                               notes=sorted(score.notes[lane], key=lambda n:n["at"])))
            initial.append({"Mix": dict(tracks=[j], parameter="Pan", percent=pan)})
        # 마지막 화음의 릴리스가 재생 종료에서 잘리지 않게 두 박에 걸쳐 감쇠한다.
        last = max(n["at"] + n["len"] for tr in tracks for n in tr["notes"])
        controls = [dict(beat=round(last - .75 + i/16, 4), action={"Mix":dict(
            tracks=list(range(len(tracks))), parameter="Expression", percent=100*(1-i/32)**2)})
            for i in range(33)]
        manifest.update(title=score.title, bpm=score.bpm, tracks=tracks, controls=controls,
                        song_info=dict(composer="Baram InfoTech LLC · Amigo Originals",
                                       description=score.description+"\n\n"+CREDITS, initial_controls=initial),
                        details=dict(movements=score.sections, credits=CREDITS))
    else:
        manifest.update(roots=list(range(len(patches))))
    path.parent.mkdir(parents=True,exist_ok=True)
    with ZipFile(path,"w") as z:
        def put(name,data,compression=ZIP_STORED):
            # ZIP 엔트리 시간은 고정하여 같은 환경의 재생성 결과를 비교할 수 있다.
            z.writestr(ZipInfo(name),data,compress_type=compression)
        for j,ident in enumerate(ids):
            put(f"samples/{j}.flac",bank[ident][2])
        put("song.json" if score else "instruments.json",json.dumps(manifest,ensure_ascii=False,separators=(",",":")),ZIP_ZSTANDARD)
        put("licenses/Amigo-MIT.txt",(ROOT/"LICENSE").read_bytes())
        put("licenses/FluidR3.txt",(ROOT/"assets/FluidR3-LICENSE.txt").read_bytes())
        put("credits/README.txt",CREDITS)


if __name__ == "__main__":
    bank = instrument_bank()
    for slug,score in zip(SLUGS,(switchyard(),parallax()),strict=True):
        write_release(ROOT/"samples/modules"/(slug+".amm"),bank,score)
    write_release(ROOT/"samples/instruments/Amigo-Tracker-Originals.ami",bank)
