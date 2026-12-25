/** Signs that no key has, with the words to find them. Each line: the sign, then its words. */
export const symbolGroups = [
  [
    'Text',
    `© copyright
® registered
™ trademark
№ number numero
§ section
¶ paragraph
• bullet point dot
· middle dot
… ellipsis dots
— em dash long
– en dash
« quote left guillemet
» quote right guillemet
“ quote left
” quote right
„ quote low german
‘ quote single left
’ apostrophe quote single right
† dagger
‡ double dagger
° degree
ª ordinal feminine
º ordinal masculine
¿ question upside spanish
¡ exclamation upside spanish
‽ interrobang`,
  ],
  [
    'Arabic',
    `، comma arabic فاصلة
؛ semicolon arabic
؟ question arabic استفهام
ـ tatweel kashida تطويل
ً tanwin fath فتحتان
ٌ tanwin damm ضمتان
ٍ tanwin kasr كسرتان
َ fatha فتحة
ُ damma ضمة
ِ kasra كسرة
ّ shadda شدة
ْ sukun سكون
ٰ small alef
ﷺ salla allah prophet صلى
ﷻ jalla jalaluh
﷽ basmala bismillah بسم
﴾ ornate bracket quran
﴿ ornate bracket quran
٪ percent arabic
٠ zero arabic
١ one arabic
٢ two arabic
٣ three arabic
٤ four arabic
٥ five arabic
٦ six arabic
٧ seven arabic
٨ eight arabic
٩ nine arabic
پ peh persian
چ cheh persian
ژ jeh persian
ڤ veh
گ gaf persian`,
  ],
  [
    'Money',
    `$ dollar
€ euro
£ pound
¥ yen yuan
¢ cent
₺ lira turkish
₹ rupee indian
₽ ruble russian
₩ won korean
₪ shekel
₫ dong
₴ hryvnia
₦ naira
₱ peso
₿ bitcoin
﷼ riyal rial ريال
¤ currency
ج.م egyptian pound جنيه
د.إ dirham emirates درهم`,
  ],
  [
    'Maths',
    `± plus minus
× times multiply
÷ divide
= equals
≠ not equal
≈ about almost equal
≡ identical
≤ less equal
≥ greater equal
< less
> greater
√ root square
∛ root cube
∞ infinity
∑ sum sigma
∏ product
∫ integral
∂ partial
∆ delta increment
∇ nabla
∈ element in
∉ not element
∩ intersection
∪ union
⊂ subset
∅ empty set
∀ for all
∃ exists
¬ not
∧ and
∨ or
∴ therefore
∠ angle
⊥ perpendicular
∥ parallel
π pi
‰ per mille
¹ one superscript
² two superscript squared
³ three superscript cubed
ⁿ n superscript
₁ one subscript
₂ two subscript
₃ three subscript
½ half
⅓ third
⅔ two thirds
¼ quarter
¾ three quarters
⅕ fifth
⅛ eighth`,
  ],
  [
    'Arrows',
    `← left arrow
→ right arrow
↑ up arrow
↓ down arrow
↔ left right arrow
↕ up down arrow
↖ up left arrow
↗ up right arrow
↘ down right arrow
↙ down left arrow
⇐ left double arrow
⇒ right double arrow implies
⇑ up double arrow
⇓ down double arrow
⇔ double arrow if and only
↩ return back arrow
↪ forward arrow
↻ clockwise reload
↺ anticlockwise undo
➜ heavy arrow
➤ arrowhead
▶ play triangle right
◀ triangle left
▲ triangle up
▼ triangle down`,
  ],
  [
    'Letters',
    `à a grave
á a acute
â a circumflex
ä a umlaut
ã a tilde
å a ring
æ ae
ç c cedilla
č c caron
ð eth
è e grave
é e acute
ê e circumflex
ë e umlaut
ğ g breve
ì i grave
í i acute
î i circumflex
ï i umlaut
ı i dotless turkish
İ i dot turkish
ł l stroke
ñ n tilde
ò o grave
ó o acute
ô o circumflex
ö o umlaut
õ o tilde
ø o stroke
œ oe
ş s cedilla
š s caron
ß sharp s german
þ thorn
ù u grave
ú u acute
û u circumflex
ü u umlaut
ý y acute
ž z caron`,
  ],
  [
    'Greek',
    `α alpha
β beta
γ gamma
δ delta
ε epsilon
ζ zeta
η eta
θ theta
ι iota
κ kappa
λ lambda
μ mu micro
ν nu
ξ xi
ρ rho
σ sigma
τ tau
υ upsilon
φ phi
χ chi
ψ psi
ω omega
Γ gamma capital
Δ delta capital
Θ theta capital
Λ lambda capital
Σ sigma capital
Φ phi capital
Ψ psi capital
Ω omega capital ohm`,
  ],
  [
    'Shapes and keys',
    `✓ check mark
✗ cross mark
★ star black
☆ star white
♥ heart
♦ diamond
♣ club
♠ spade
♪ note music
♫ notes music
■ square black
□ square white
● circle black
○ circle white
◆ diamond black
◇ diamond white
☐ box empty
☑ box checked
⌘ command key
⌥ option alt key
⌃ control key
⇧ shift key
⇥ tab key
⎋ escape key
⌫ backspace delete key
⏎ return enter key
␣ space key`,
  ],
];

/** Faces made of letters, for places that show no emoji. */
export const faceGroups = [
  [
    'Happy',
    `(^_^)|smile
(^‿^)|smile
(◕‿◕)|cute smile
(≧▽≦)|laugh joy
(＾▽＾)|joy
ヽ(•‿•)ノ|hooray
\\(^o^)/|hooray
(｡◕‿◕｡)|cute
(¬‿¬)|smirk
(•‿•)|smile
:-)|smile
;-)|wink`,
  ],
  [
    'Love',
    `(♥‿♥)|love
(づ｡◕‿‿◕｡)づ|hug
(っ◔◡◔)っ|hug
(´･ω･\u0060)♡|love
(˘³˘)♥|kiss
<3|heart`,
  ],
  [
    'Sad',
    `(╥﹏╥)|cry
(ಥ﹏ಥ)|cry
(T_T)|cry
(._.)|sad
(◞‸◟)|sad
:-(|sad`,
  ],
  [
    'Angry',
    `(ಠ_ಠ)|disapproval look
(╯°□°)╯︵ ┻━┻|table flip
┬─┬ノ( º _ ºノ)|table back
(ง'̀-'́)ง|fight
(>_<)|ouch
(-_-)|annoyed`,
  ],
  [
    'Other',
    `¯\\_(ツ)_/¯|shrug
(•_•)|stare
(⊙_⊙)|surprised
(o_O)|confused
(¬_¬)|doubt
(⌐■_■)|cool glasses
(－_－) zzZ|sleep
ʕ•ᴥ•ʔ|bear
(=^･ω･^=)|cat
(\\_/)|rabbit
¯\\(°_o)/¯|dont know
(•̀ᴗ•́)و|good luck`,
  ],
];
