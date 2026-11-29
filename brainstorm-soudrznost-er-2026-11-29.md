# Soudržnost ér: aby každá éra vypadala, zněla a fungovala jako ta éra

_Brainstorm — 2026-11-29_
_Jazyk: čeština · Režim: sbíhání (converge)_

## Kontext

Verze 2.2.0 dokončila plán z [brainstorm-vekysveta-2026-11-26.md](brainstorm-vekysveta-2026-11-26.md):
pět ér, povyšování, finále s Projektem, síň slávy a kampaně přes éry. Vše proběhlo za tři dny a obsah rostl
rychleji, než se ověřoval. Brána z původního plánu („po kroku 2 zahrát starověk proti moderně a rozhodnout“)
byla přeskočena. Uživatel chce, aby každá éra působila jako ta éra: hudba, zvuky, vizuál zbraní a zániku,
modely použitelné ve hře a plně funkční mechanika. Audit (tři průzkumy kódu) našel tyto nesoulady:

**Mechanika:** schopnosti se řídí linií (`is_harvester`, `is_engineer`, `carries_troops` v
`crates/sim/src/sim/eras.rs:252-262`, léčení přes `heal_per_sec`), takže by se měly přenášet do všech ér.
Testy je ale ověřují jen v Moderní éře.
- Netestováno: léčení (Ranhojič, Felčar, Ošetřovatel, Medtech), obsazování a opravy (Stavitel, Ženista,
  Průkopník, Fabrikátor), převoz pěchoty (Vůz, Nákladák, Vznášecí transportér), těžba (Rudný vůz, Parní
  sběrač, Sběrný dron) a flak proti dvojplošníkům.
- Povýšení je testované jen u 2–3 linií.
- AI pro každou obtížnost a každou éru má jen čísla v `docs/balance.md`, žádný test.
- Katapult nemá minimální dostřel.

**Vizuál zbraní** (`ProjectileStyle` v `crates/sim/src/sim/catalog.rs:345`, pohled v `src/view/effects.rs:251-265`,
záblesky a zásahy v `crates/sim/src/sim/combat.rs:546-575`, `:704-735`, smrt v `:812-825`):
- Balvan katapultu dělá plný výbuch granátu (ShellImpact, spálenina, zvuk výbuchu).
- Šípy, kopí a smrt pěšáka ve všech érách dělají ohnivou kouli a obláček kouře (BulletImpact).
- Muškety, karabiny a opakovačky nemají záblesk ani dým, záblesk dostanou jen Shell, ArtilleryShell a Missile.
- Budoucí zbraně (pulzní puška, blaster, lasery Interceptoru, laserová věž, Projekt) jsou žlutá stopovka.
  Lancer střílí raketovou kapsli, Hover Tank střílí granát a železniční dělo letí obloukem.
- Budovy všech ér se hroutí v ohni (BuildingCollapse, 9 ohnivých koulí) a při poškození hoří. Commit
  `ac693bb` omezil kouř a oheň jen u jednotek (`damage_feedback.rs:170-185`).

**Zvuk** (`src/audio/`, `tools/audio/`):
- Hudba éru vůbec nezná, bojová skladba se volí podle `matches_started % 2` (`src/audio/sound.rs` ~430).
- Pohyb (`battle_noise.rs:79-94`):
  - Dragoun, Kyrysník, Polní dělo a Rudný vůz mají pásové motory místo kopyt.
  - Dvojplošník, dvojplošný bombardér a Interceptor mají pásové motory, protože letadla propadnou do
    `TrackedEngines`.
  - Vznášedla a Sběrný dron mají pásové motory.
- Výstřely:
  - Puškařova opakovačka zní jako AK nebo SKS.
  - Kulomet dvojplošníku je AR-15.
  - Bomby dvojplošníku zní jako dělo, bomby Bomberu jako raketa.
  - Lancer má zvuk dnešní rakety.
  - Hover Tank má zvuk tankového děla.
  - Železniční dělo zní jako houfnice.
  - Bombardierovy ruční granáty zní jako granátomet.
- Hlas „vehicle“ („Armour ready“, „Crew standing by“) mluví i za jezdce, vozy, katapult a polní dělo
  (`unit_voices.rs` ~56, `tools/audio/voice.py` ~60).
- Výpadek energie nemá zvuk. Stavba, zbourání a zabrání budov mají jeden zvuk pro všechny éry.

**Modely jsou v pořádku:** pěchota má 4–5,5 tisíce trojúhelníků, vozidla 10–16 tisíc a zdi a palisády ≈650–1100.
- Nejsou žádné LOD.
- Nejsou čísla ms na snímek pro velkou bitvu po érách, jen CPU sekundy za 40 s zachyceného běhu
  (`docs/development.md:103-145`).
- Statické zůstávají letadla (vrtule a rotory se točí v kódu), Landship, vznášedla, Pillbox, Watchtower a Cannon Tower.

## Předpoklady

- Ekonomika a statistiky jednotek se nemění. Jde o pohled, zvuk, testy a opravy chyb, které testy najdou.
- Vizuální rozlišení zbraní jde udělat v pohledu bez změny simulace. Kde ne (změna dráhy nebo doby letu
  ovlivní zásah), změní se otisky. Pak se přenahrají a commit to uvede.
- Všechny zvuky a hudba vznikají v `tools/audio/` a modely v `tools/blender/`. Výstupy se neupravují ručně.
- Bez externích nahrávek. Pokud nějaká přibude, musí být CC0 a uvedená v README.
- Kampaň v Moderní éře se nemění, kromě oprav, které zasáhnou všechny éry stejně.

## Hlavní směr

**Řada samostatných commitů „soudržnost ér“, každý po `make check`.** Pořadí jde od levného a odhalujícího
k drahému a vkusovému:

1. **Testy rolí ve všech érách.**
   - Pro každou éru a linii, kde člen existuje: léčitel léčí, stavitel obsazuje a opravuje (a pokládá miny,
     kde to linie umí), transport veze pěchotu, sběrač těží a vrací krystaly.
   - Flak sestřelí dvojplošník i Interceptor.
   - Povýšení projde pro každou linii a každý přechod éry.
   - AI každé obtížnosti v každé éře staví, rozšiřuje se a útočí.
   - Chyby, které testy najdou, se opraví ve stejném commitu nebo v navazujícím commitu `fix`.
2. **Vizuál zbraní podle éry.** Každý vizuální styl zbraně dostane vlastní podobu:
   - šíp a oštěp: jiskra nebo prach, žádný oheň;
   - balvan: prach a odlétající kamení, žádná spálenina, žádný výbuch;
   - mušketa, karabina a puška: záblesk a obláček bílého dýmu u hlavně;
   - laser: okamžitý paprsek, který krátce dosvítí;
   - pulzní a blasterová střela: barevná rychlá střela bez oblouku;
   - železniční dělo: rovná zářící stopa bez oblouku;
   - Lancer: energetické kopí místo rakety.

   Smrt pěšáka bez ohnivé koule.
3. **Zánik a poškození budov podle éry.**
   - Starověké a prachové budovy se hroutí do prachu a trosek dřeva a kamene. Při poškození se kouří,
     ale nehoří jako palivo.
   - Průmyslová a pozdější éra si ponechají dnešní oheň.
4. **Zvukové efekty podle éry.**
   - Pohyb: kopyta pro koně Střelného prachu, pístový motor s vrtulí pro dvojplošníky, hukot pro vznášedla
     a dron.
   - Výstřely: opakovačka, kulomet dvojplošníku, pád bomby, energetické a železniční výstřely, hod ručního
     granátu.
   - Hlasy: sada „cavalry“ nebo „crew“ pro zvířata a vozy bez slova „armour“.
   - Budovy: zvuk výpadku energie, zřícení dřevěné budovy a kamenné budovy.
5. **Test anachronismů** jako trvalá pojistka nad body 2–4.
   - Tabulka v kódu říká, co éra smí: vizuální styly a efekty zásahu, zvukové sady pohybu a výstřelu,
     hlasové sady.
   - Test projde všechny `UnitKind` a `BuildingKind` a selže na první nesrovnalosti, podobně jako otisky.
   - Vkus test nezachytí, k tomu slouží bod 7.
6. **Hudba podle éry.** Skladby generuje `tools/audio/`:
   - každá éra má vlastní klidnou a bojovou variantu, šarvátka hraje hudbu své éry;
   - perzistentní svět hraje éru, ve které právě je, a při přechodu éry hudba přejde;
   - menu, vítězství a porážka zůstávají společné.
7. **Měření a prohlídka.**
   - `make capture` velké bitvy v každé éře, CPU čas a ms na snímek zapsané do `docs/development.md`.
   - LOD se řeší jen tehdy, když čísla ukážou problém.
   - Zachycená scéna každé éry slouží k prohlídce očima a ušima.

Dokumentace: `docs/eras.md` (co éra vypadá a zní), `docs/audio.md` (sady zvuků a hudba po érách),
`docs/development.md` (měření).

## Zvažované varianty

- **Jednorázový úklid bez testu anachronismů.** Zamítnuto. Každá nová jednotka by mohla vrátit šíp,
  který bouchá.
- **Nejdřív provozovat svět pro kamarády (směr B).** Odloženo až za tuto řadu. Svět ukazuje všechny éry,
  takže nesoulad by tam byl vidět nejvíc.
- **Nový obsah (frakce, námořnictvo).** Odloženo, šíře už je velká.
- **LOD hned.** Odloženo, dokud měření nepotvrdí potřebu.

## Rizika a jejich zmírnění

| Riziko | Pravděpodobnost / dopad | Zmírnění |
|---|---|---|
| Změna dráhy střel (železniční dělo bez oblouku) změní simulaci a otisky | střední / střední | Nejdřív zkusit čistě vizuální dráhu nad stejným časem letu. Když to nejde, přenahrát `tests/fingerprints.txt` a napsat to do commitu i do poznámek k vydání (staré záznamy her). |
| Testy rolí najdou skutečné chyby a bod 1 nabobtná | střední / nízký | Opravovat po jedné chybě v commitech `fix`. Rozsah bodu 1 je „test existuje a prochází“. |
| Generovaná hudba pěti ér zní stejně nebo lacině | střední / střední | Jeden motiv a instrumentace podle éry. Poslechnout před commitem a ladit generátor, ne výstup. |
| Nové efekty (paprsky, dým) zdraží snímek ve velké bitvě | nízká / střední | Měřit `make capture` před a po bodu 2. Paprsky a dým sdílí materiály podobně jako dnešní efekty. |
| Nový `ProjectileStyle` v simulaci posune pořadí v záznamech | nízká / vysoký | Nové varianty přidávat na konec. Zvážit vizuální styl jako vlastnost pohledu (mapa zbraň → vzhled), ne simulace. |
| Test anachronismů bude křehký a otravný | nízká / nízký | Tabulka podle éry, ne podle jednotky. Výjimky musí být v kódu výslovně pojmenované. |

## Otevřené otázky

- **Rozsah hudby:** pět párů zcela nových skladeb, nebo jeden motiv přes všechny éry s instrumentací podle éry
  (bubny a flétna, píšťala a buben, dechovka, dnešní, syntezátor)? Doporučení: motiv a instrumentace, protože
  je levnější a hra působí jednotněji. `/feature` to musí rozhodnout s uživatelem.
- **Minimální dostřel obléhacích zbraní** (Katapult, Polní dělo, Obléhací dělo, Houfnice, Železniční dělo):
  je to herní pravidlo, mění simulaci i rovnováhu. Přidat ho v této řadě, nebo nechat na jindy?
- **Kde bydlí vizuální styl zbraně:** rozšířit `ProjectileStyle` v simulaci, nebo zavést mapu zbraň → vzhled
  v pohledu? Rozhodne plán bodu 2 podle toho, co mění otisky.
- **Animace statických modelů** (Landship, vznášedla, letadla): patří do této řady, nebo do samostatného
  kroku modelů?
- **Infanterie a smrt:** stačí odstranit ohnivou kouli, nebo přidat i výkřik a zvuk pádu podle éry?

## Další kroky

- `/feature brainstorm-soudrznost-er-2026-11-29.md`: postavit řadu po bodech 1–7, každý bod jako
  samostatný commit.
- Po bodu 1 krátce zhodnotit, co testy našly, než se pokračuje do vizuálu.
- Potom se vrátit ke směru B (svět pro kamarády, `docs/server.md:108`) a k otevřeným bodům podpisu a přejmenování.

## Vnější vstupy

- `scout` (stav projektu): inventura funkcí, otevřené body v docs, verze 2.2.0, testy a CI. Upozornil na rozpor
  v počtu misí kampaně: README uvádí „ten Coalition“, `docs/levels.md` uvádí 12 + 8.
- `scout` (zvuk): hudba ignoruje éru. Sestavil tabulku nesouladů pohybových smyček, výstřelů a hlasů.
- `scout` (vizuál a modely): tabulka vizuálních stylů a efektů po érách, počty trojúhelníků z glb, žádné LOD,
  přehled animací.
- `scout` (mechanika): role řízené linií, mezery v testech po érách, chybí minimální dostřel, podpůrné
  schopnosti se po érách nemění.

## Výsledek

Směr obstál a body 1–7 jsou postavené (2026-11-29).
- **Testy rolí** nenašly žádnou chybu v mechanice. AI každé obtížnosti útočí ve všech érách.
- **Vzhled střel** je samostatné pole `ShotLook`, takže `ProjectileStyle` zůstal a otisky se nezměnily.
  `WORLD_PROTOCOL` stoupl na 10.
- **Otevřené otázky rozhodnuté s uživatelem:**
  - hudba je jeden motiv s instrumentací podle éry;
  - minimální dostřel ani animace statických modelů nejsou v této řadě;
  - smrt pěšáka má zvuk podle éry.
- **Revize našla** barráž a miny, které éru ignorovaly. Opraveno a pokryto testem anachronismů.
