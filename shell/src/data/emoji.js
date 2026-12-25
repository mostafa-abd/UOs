/**
 * Every emoji with its name and words to find it, in English and Arabic. Made from the lists of
 * Unicode (emoji-test.txt 16.0, CLDR 46), which are under the licence in emoji-license.txt. Each
 * line: the emoji (* when the skin has colours), its name, words, Arabic words.
 */
export const groups = [
  ["Smileys & Emotion", `😀|grinning face|cheerful cheery happy laugh nice|أسنان ابتسام ابتسامة سعيد
😃|grinning face with big eyes|awesome happy mouth open smile|أسنان ابتسام ابتسامة ابتسم
😄|grinning face with smiling eyes|happy laugh lol mouth open|أعين ابتسام ابتسامة عين
😁|beaming face with smiling eyes|grin grinning happy nice smile|أسنان أعين إشراقة ابتسامة
😆|grinning squinting face|closed eyes haha hahaha happy|ابتسامة راض ضحك قهقه
😅|grinning face with sweat|cold dejected excited mouth nervous|سترس عرق مبسوط متوتر
🤣|rolling on the floor laughing|crying face funny haha happy|أرض بكاء تبكي تدحرج
😂|face with tears of joy|crying feels funny haha happy|دموع ضحك فرح قهقه
🙂|slightly smiling face|happy smile|ابتسامة سعيد فرح وجه
🙃|upside-down face|hehe smile|مقلوب ههه وجه
🫠|melting face|disappear dissolve embarrassed haha heat|إحراج اختفاء تذويب ذوبان
😉|winking face|flirt heartbreaker sexy slide tease
😊|smiling face with smiling eyes|blush glad satisfied smile|ابتسام بتسم بسمة خجول
😇|smiling face with halo|angel angelic angels blessed fairy
🥰|smiling face with hearts|3 adore crush ily love|أحب أعشق إعجاب ابتسامة
😍|smiling face with heart-eyes|143 bae feels hearts ily|ابتسام بسمة حب رومانس
🤩|star-struck|excited eyes face grinning smile|أعين بسمة عينان عيون
😘|face blowing a kiss|adorbs bae flirt heart ily|بوسة حب رومانس رومانسي
😗|kissing face|143 date dating flirt ily
☺️|smiling face|happy outlined relaxed smile
😚|kissing face with closed eyes|143 bae blush date dating|بوسة قبلة متورد مسكر
😙|kissing face with smiling eyes|143 closed date dating flirt
🥲|smiling face with tear|glad grateful happy joy pain
😋|face savoring food|delicious eat full hungry smile|أكل جائع جوعان ذاكي
😛|face with tongue|awesome cool nice party stuck-out|احتفال حفلة عظيم كول
😜|winking face with tongue|crazy epic eye funny joke|بضحك عين غريب غمزة
🤪|zany face|crazy eye eyes goofy large|أخوت صغير عين عيون
😝|squinting face with tongue|closed eye eyes gross horrible|عين عيون لسان مقرف
🤑|money-mouth face|paid|بؤ تم ثروة ثري
🤗|smiling face with open hands|hug hugging|ابتسامة سعيد عبوطة عناق
🤭|face with hand over mouth|giggle giggling oops realization secret|أوبس تقهقه سر قهقهة
🫢|face with open eyes and hand over mouth|amazement awe disbelief embarrass gasp|إحراج حيرة خوف دهشة
🫣|face with peeking eye|captivated embarrass hide hiding peep|تحديق مفتون
🤫|shushing face|quiet shh|اخرس اصمت اهدأ سكون
🤔|thinking face|chin consider hmm ponder pondering|أفكر تأمل تفكير وجه
🫡|saluting face|good luck ma’am OK respect|احترام تحية تحيّة حسنًا
🤐|zipper-mouth face|keep quiet secret shut|بؤ تم سر سوستة
🤨|face with raised eyebrow|disapproval disbelief distrust emoji hmm|شاكك كولبير متفاجئ مشكك
😐|neutral face|awkward blank deadpan expressionless fine|جمود حياد حيادية غيران
😑|expressionless face|awkward dead fine inexpressive jealous|تعبير غريب غيران غيور
😶|face without mouth|awkward blank expressionless mouthless mute|بؤ تم سر سكون
🫥|dotted line face|depressed disappear hidden hide introvert
😶‍🌫️|face in clouds|absentminded fog head
😏|smirking face|boss dapper flirt homie kidding|تكلف حاجب حواجب خبث
😒|unamused face|... bored fine jealous jel
🙄|face with rolling eyes|eyeroll shade ugh whatever|أعين أف أوف طوافة
😬|grimacing face|awk awkward dentist grimace grinning|أسنان ابتسامة بسمة حركات
😮‍💨|face exhaling|blow blowing exhale exhausted gasp|إحباط راحة زفير سعال
🤥|lying face|liar lie pinocchio|بينوكيو كاذب كذاب كذب
🫨|shaking face|crazy daze earthquake omg panic|اندهاش اهتزاز ذعر ذهول
🙂‍↔️|head shaking horizontally|no shake
🙂‍↕️|head shaking vertically|nod yes
😌|relieved face|calm peace relief zen
😔|pensive face|awful bored dejected died disappointed|تأمل تعاسة تعيس حزن
😪|sleepy face|crying good night sad sleeping|أبكي بكاء بكي تبكي
🤤|drooling face||بزق شهي لذيذ لعاب
😴|sleeping face|bed bedtime good goodnight nap|تثاؤب تعبان تعسيلة شخير
🫩|face with bags under eyes|bored exhausted fatigued late sleepy|متعب مرهق نعاس
😷|face with medical mask|cold dentist dermatologist doctor dr|انفلونزا برد بكتيريا جراثيم
🤒|face with thermometer|ill sick|ترمومتر تعبان حرارة ساخن
🤕|face with head-bandage|hurt injury ouch|ألم إصابة جرح عصابة
🤢|nauseated face|gross nasty sick vomit|استفراغ استفرغ اشمئزاز تقيأ
🤮|face vomiting|barf ew gross puke sick|استفراغ تقيؤ قيء مريض
🤧|sneezing face|fever flu gesundheit sick sneeze|انفلونزا حرارة حمة زكام
🥵|hot face|dying feverish heat panting red-faced|حار حمى سخن عيان
🥶|cold face|blue blue-faced freezing frostbite icicles|أزرق بارد تثليج متجمد
🥴|woozy face|dizzy drunk eyes intoxicated mouth|ثمل دائخ دايخ دوار
😵|face with crossed-out eyes|dead dizzy feels knocked sick|تعبان دائخ دايخ دوار
😵‍💫|face with spiral eyes|confused dizzy hypnotized omg smiley|حلزون حيرة دائخ دوامة
🤯|exploding head|blown explode mind mindblown no|انفجار متفاجئ مصدوم وجه
🤠|cowboy hat face|cowgirl|برنيطة قبعة كاوبوي وجه
🥳|partying face|bday birthday celebrate celebration excited|أحتفل احتفال بوق حفلة
🥸|disguised face|eyebrow glasses incognito moustache mustache|أنف خشن رجولي قناع
😎|smiling face with sunglasses|awesome beach bright bro chilling|ابتسام ابتسامة استرخاء بحر
🤓|nerd face|brainy clever expert geek gifted|خبير دافور ذكي عبقري
🧐|face with monocle|classy fancy rich stuffy wealthy|باهظ تحقيق تدقيق غني
😕|confused face|befuddled confusing dunno frown hm|آسف أسف حائر حزين
🫤|face with diagonal mouth|confused confusion disappointed doubt doubtful|شك محبط مرتبك
😟|worried face|anxious butterflies nerves nervous sad|حزين ستريس قلق متفاجئ
🙁|slightly frowning face|sad|حزين زعلان عابس وجه
☹️|frowning face|sad|حزين زعلان عابس عبوس
😮|face with open mouth|believe forgot omg shocked surprised|فم متفاجئ مصدوم مندهش
😯|hushed face|epic omg stunned surprised whoa|عجيب متفاجئ مدهوش مذهول
😲|astonished face|cost no omg shocked totally|مصدوم مندهش وجه
😳|flushed face|amazed awkward crazy dazed dead
🥺|pleading face|begging big eyes mercy not|استعطاف تحديق تذلل توسل
🥹|face holding back tears|admiration aww cry embarrassed feelings|امتنان بكاء حزين غاضب
😦|frowning face with open mouth|caught guard scared scary surprise|شو عابس عبوس فم
😧|anguished face|forgot scared scary stressed surprise|تألم تعيس خائف متعب
😨|fearful face|afraid anxious blame scared worried|خائف مرعوب مهموم هم
😰|anxious face with sweat|blue cold eek mouth nervous|أزرق توتر خائف خوف
😥|sad but relieved face|anxious call close complicated disappointed|احباط حزين خي عرق
😢|crying face|awful feels miss sad tear|اشتقت اشتياق بكاء تعيس
😭|loudly crying face|bawling sad sob tear tears|بكاء تعيس حزن حزين
😱|face screaming in fear|epic fearful munch scared screamer|خائف خرعة خوف ذعر
😖|confounded face|annoyed confused cringe distraught feels|تائه حائر ضائع غاضب
😣|persevering face|concentrate concentration focus headache persevere|تركيز ثابر جدية صداع
😞|disappointed face|awful blame dejected fail losing|تعيس حزين زعل زعلان
😓|downcast face with sweat|close cold feels headache nervous|برد توتر حزين خائف
😩|weary face|crying fail feels hungry mad|تعبان تعيس جائع غضب
😫|tired face|cost feels nap sad sneeze|احساس تعب تعبان حزين
🥱|yawning face|bedtime bored goodnight nap night|تثاؤب ضيق متعب متململ
😤|face with steam from nose|anger angry feels fume fuming|بخار جنون عصبي غاضب
😡|enraged face|anger angry feels mad maddening|أحمر جنون غاضب غضب
😠|angry face|anger blame feels frustrated mad|تلوم جنون غاضب غضب
🤬|face with symbols on mouth|censor cursing cussing mad pissed|رقابة سب سباب شتائم
😈|smiling face with horns|demon devil evil fairy fairytale|ابتسام حدوتة خرافة عصبي
👿|angry face with horns|demon devil evil fairy fairytale|إبليس حدوتة خرافة شيطان
💀|skull|body dead death face fairy|جسم جمجمة حدوتة خرافة
☠️|skull and crossbones|dead death face monster|جسد جمجمة شبح عظام
💩|pile of poo|bs comic doo dung face|براز تفو خراء خيسه
🤡|clown face||مهرج وجه
👹|ogre|creature devil face fairy fairytale|إبليس جني حدوتة خرافة
👺|goblin|angry creature face fairy fairytale
👻|ghost|boo creature excited face fairy|جني حدوتة خرافة شبح
👽|alien|creature extraterrestrial face fairy fairytale|إليان حدوتة خرافة فضاء
👾|alien monster|creature extraterrestrial face fairy fairytale|إليان بيكسل حدوتة خرافة
🤖|robot|face monster
😺|grinning cat|animal face mouth open smile|ابتسام بؤ بسة بسينة
😸|grinning cat with smiling eyes|animal face smile|ابتسام بسينة بيسة حيوان
😹|cat with tears of joy|animal face laugh laughing lol|بسينة بيسة حيوان دمعة
😻|smiling cat with heart-eyes|animal face love smile|أعين ابتسامة بسمة بسين
😼|cat with wry smile|animal face ironic|استهزاء بسينة بيسة حيوان
😽|kissing cat|animal closed eye eyes face|بسينة بوسة بيسة تقبيل
🙀|weary cat|animal face oh surprised|بسينة حيوان رباه قط
😿|crying cat|animal face sad tear|أبكي بسة بسينة بكاء
😾|pouting cat|animal face|بس بسينة بيسة تكشير
🙈|see-no-evil monkey|embarrassed face forbidden forgot gesture|إشارة اختباء تأشير حيوان
🙉|hear-no-evil monkey|animal ears face forbidden gesture|إشارة اذن تلميح حيوان
🙊|speak-no-evil monkey|animal face forbidden gesture not|إشارة اصمت تأشير تكلم
💌|love letter|heart mail romance valentine|حب خطاب رومانس رومانسية
💘|heart with arrow|143 adorbs cupid date emotion|حب رومانس رومنس سهم
💝|heart with ribbon|143 anniversary emotion ily kisses|143 xoxo احبك بابيون
💖|sparkling heart|143 emotion excited good ily|xoxo إثارة احبك حب
💗|growing heart|143 emotion excited heartpulse ily|xoxo إثارة اثارة تشويق
💓|beating heart|143 cardio emotion heartbeat ily|حب خفقان غرام قلب
💞|revolving hearts|143 adorbs anniversary emotion|جذاب حب قلب مثير
💕|two hearts|143 anniversary date dating emotion|143 xoxo أحبة احبك
💟|heart decoration|143 emotion hearth purple white|بنفسجي حنين قلب مشاعر
❣️|heart exclamation|heavy mark punctuation|تعجب حب رمز قلب
💔|broken heart|break crushed emotion heartbroken lonely|انكسار حزين فارط قلب
❤️‍🔥|heart on fire|burn love lust sacred|حب حريق عشق قلب
❤️‍🩹|mending heart|healthier improving recovering recuperating well
❤️|red heart|emotion love|احبك بحبك حب رمز
🩷|pink heart|143 adorable cute emotion ily|أحبك إعجاب حب زهري
🧡|orange heart|143|أورانج برتقالة برتقالي قلب
💛|yellow heart|143 cardiac emotion ily love|143 أصفر احبك حب
💚|green heart|143 emotion ily love romantic|أخضر احبك حب رومنسية
💙|blue heart|143 emotion ily love romance|أزرق احبك حب رومانس
🩵|light blue heart|143 cute cyan emotion ily|إعجاب استثنائي حب رقيق
💜|purple heart|143 bestest emotion ily love|١٤٣ أرجواني احبك ارجواني
🤎|brown heart|143|بني حب قلب يحب
🖤|black heart|evil wicked|أسود شر شرير قلب
🩶|grey heart|143 emotion gray ily love|أحبك حب رمادي صخري
🤍|white heart|143|أبيض أشكال بياض حب
💋|kiss mark|dating emotion heart kissing lips
💯|hundred points|100 a+ agree clearly definitely|100 اكيد درجة مزبوط
💢|anger symbol|angry comic mad upset|جنون غضب مجنون مشاعر
💥|collision|bomb boom collide comic explode|انفجار بوم تصادم فرقع
💫|dizzy|comic shining shooting star stars|دوار دوخة ساطع شهاب
💦|sweat droplets|comic drip drops splashing squirt|تمرين رش شتا شتي
💨|dashing away|cloud comic fart fast go|جري دخان ريح سريع
🕳️|hole
💬|speech balloon|bubble comic dialog message sms
👁️‍🗨️|eye in speech bubble|balloon witness
🗨️|left speech bubble|balloon dialog
🗯️|right anger bubble|angry balloon mad
💭|thought balloon|bubble cartoon cloud comic daydream
💤|ZZZ|comic good goodnight night sleep|zzz تعب تعبان رمز`],
  ["People & Body", `👋*|waving hand|bye cya g2g greetings gtg|أهلا باي تأشير ترحيب
🤚*|raised back of hand|backhand|أنا كف مرحبا مرفوع
🖐️*|hand with fingers splayed|raised stop|إصبع تباعد توقف جسد
✋*|raised hand|5 five high stop|برافو توقف جسد ستوب
🖖*|vulcan salute|finger hand hands|إصبع جسد سبوك فولكان
🫱*|rightwards hand|handshake hold reach shake|يد يصافح يمين
🫲*|leftwards hand|handshake hold reach shake|يد يسار يصافح
🫳*|palm down hand|dismiss drop dropped pick shoo|إسقاط تجاهل صرف طرد
🫴*|palm up hand|beckon catch come hold know|إيماءة التقاط تعال عرض
🫷*|leftwards pushing hand|block five halt high hold|إيقاف انتظار توقف حسبك
🫸*|rightwards pushing hand|block five halt high hold|إيقاف انتظار انتظر تمهل
👌*|OK hand|awesome bet dope fleek fosho|أوكي بالضبط تمام عظيم
🤌*|pinched fingers|gesture hand hold huh interrogation|أصابع انتظر تهكّم جسم
🤏*|pinching hand|amount bit fingers little small|أصابع تافه شوي صغير
✌️*|victory hand|peace
🤞*|crossed fingers|hand luck
🫰*|hand with index finger and thumb crossed|&lt;3 expensive heart love money
🤟*|love-you gesture|fingers hand ILY three
🤘*|sign of the horns|finger hand rock-on
🤙*|call me hand|hang loose Shaka
👈*|backhand index pointing left|finger
👉*|backhand index pointing right|finger
👆*|backhand index pointing up|finger
🖕*|middle finger|hand
👇*|backhand index pointing down|finger
☝️*|index pointing up|finger hand this
🫵*|index pointing at the viewer|finger hand poke you
👍*|thumbs up|+1 good hand like yes|أعلى أوكي إبهام إشارة
👎*|thumbs down|-1 bad dislike good hand|آفاا أسفل إبهام رفض
✊*|raised fist|clenched hand punch solidarity
👊*|oncoming fist|absolutely agree boom bro bruh
🤛*|left-facing fist|leftwards
🤜*|right-facing fist|rightwards
👏*|clapping hands|applause approval awesome congrats congratulations|أصلي أيادي تزقيف تصفيق
🙌*|raising hands|celebration gesture hooray praise raised|إشارة احتفال اليدان تأشير
🫶*|heart hands|&lt;3 love you|أحبك حب قلب يدان
👐*|open hands|hug jazz swerve|إثارة تحمس حماس عبطة
🤲*|palms up together|cupped dua hands pray prayer|أتمنى أمنية استخارة دعاء
🤝*|handshake|agreement deal meeting|اتفاق اجتماع صفقة مصافحة
🙏*|folded hands|appreciate ask beg blessed bow|آمين إشارة إنشالله استخارة
✍️*|writing hand|write|اكتب تكتب كتابة يد
💅*|nail polish|bored care cosmetics done makeup|أظافر إكلادور تجميل زهق
🤳*|selfie|camera phone|سيلفي كاميرا موبايل هاتف
💪*|flexed biceps|arm beast bench bodybuilder bro|تمارين جيم رياضة عضلات
🦾|mechanical arm|accessibility prosthetic|ترقيع روبوت صناعية يد
🦿|mechanical leg|accessibility prosthetic|ترقيع رجل ركلة روبوت
🦵*|leg|bent foot kick knee limb|رجل رِجل ركبة ركل
🦶*|foot|ankle feet kick stomp|أقدام تعثر دس رِجل
👂*|ear|body ears hear hearing listen|أذن استماع استمع جسم
🦻*|ear with hearing aid|accessibility hard|سماعة طب وجه
👃*|nose|body noses nosey odor smell|أنف جسم حشري حشور
🧠|brain|intelligent smart|حاذق دماغ ذكي مخ
🫀|anatomical heart|beat cardiology heartbeat organ pulse|إنسان جسم دقات عضو
🫁|lungs|breath breathe exhalation inhalation organ|تنفّس جسم رئتان زفير
🦷|tooth|dentist pearly teeth white|أبيض أسنان سن سِنَّ
🦴|bone|bones dog skeleton wishbone|ترقوة عضمة عظام عظم
👀|eyes|body face googly look looking|أعين بص تبحلق عينان
👁️|eye|1 body one|جسد عسلي عين
👅|tongue|body lick slurp|جسم لحس لحسة لسان
👄|mouth|beauty body kiss kissing lips|براطم بوسة تقبيل جسم
🫦|biting lip|anxious bite fear flirt flirting|إثارة خوف شفاه قبلة
👶*|baby|babies children goo infant newborn|أطفال بيبي حامل حبل
🧒*|child|bright-eyed grandchild kid young younger|حفيد صغير طفل ولد
👦*|boy|bright-eyed child grandson kid son|ذكر شاب شب صبي
👧*|girl|bright-eyed child daughter granddaughter kid|أنثى إبنة بنت بنتوتة
🧑*|person|adult|بالغ راشد شخص كبير
👱*|person: blond hair|blond-haired human|أشخاص أشقر إنسان رجل
👨*|man|adult bro|أخ اشقر بالغ خي
🧔*|person: beard|bearded whiskers|دقن شخص لحية ملتحي
🧔‍♂️*|man: beard|bearded whiskers|رجل لحية
🧔‍♀️*|woman: beard|bearded whiskers|امرأة لحية
👨‍🦰*|man: red hair
👨‍🦱*|man: curly hair
👨‍🦳*|man: white hair
👨‍🦲*|man: bald
👩*|woman|adult lady|أشقر أنثى أنسة امرأة
👩‍🦰*|woman: red hair
🧑‍🦰*|person: red hair
👩‍🦱*|woman: curly hair
🧑‍🦱*|person: curly hair
👩‍🦳*|woman: white hair
🧑‍🦳*|person: white hair
👩‍🦲*|woman: bald
🧑‍🦲*|person: bald
👱‍♀️*|woman: blond hair|blond-haired blonde|امرأة سيدة شقراء
👱‍♂️*|man: blond hair|blond-haired|أشقر رجل
🧓*|older person|adult elderly grandparent wise|جد ختيار رجل شايب
👴*|old man|adult bald elderly gramps grandfather|أشخاص جد جدو رجل
👵*|old woman|adult elderly grandma grandmother granny|أشخاص امرأة تيتا جدة
🙍*|person frowning|annoyed disappointed disgruntled disturbed frustrated|أشخاص إشارة إمرأة حزين
🙍‍♂️*|man frowning|annoyed disappointed disgruntled disturbed frustrated|إشارة تأشير رجل عابس
🙍‍♀️*|woman frowning|annoyed disappointed disgruntled disturbed frustrated|عبوسة متجهمة
🙎*|person pouting|disappointed downtrodden frown grimace scowl|أشخاص إشارة إمراة تجهم
🙎‍♂️*|man pouting|disappointed downtrodden frown grimace scowl|تأشير رجل عابس عبوس
🙎‍♀️*|woman pouting|disappointed downtrodden frown grimace scowl|عبوسة متجهمة
🙅*|person gesturing NO|forbidden gesture hand not prohibit|أشخاص امرأة توقف سيدة
🙅‍♂️*|man gesturing NO|forbidden gesture hand not prohibit|إشارة تأشير كلا لا
🙅‍♀️*|woman gesturing NO|forbidden gesture hand not prohibit
🙆*|person gesturing OK|exercise gesture hand omg|أشخاص إشارة تمرين مضبوط
🙆‍♂️*|man gesturing OK|exercise gesture hand omg|تأشير تمرين رجل موافق
🙆‍♀️*|woman gesturing OK|exercise gesture hand omg|موافقة
💁*|person tipping hand|fetch flick flip gossip sarcasm|أشخاص امرأة بجدية بقشيش
💁‍♂️*|man tipping hand|fetch flick flip gossip sarcasm|ثرثرة ديفا ساخر سخرية
💁‍♀️*|woman tipping hand|fetch flick flip gossip sarcasm
🙋*|person raising hand|gesture here know me pick|أشخاص أعرف أنا إشارة
🙋‍♂️*|man raising hand|gesture here know me pick|أجيب أسئلة أعرف أنا
🙋‍♀️*|woman raising hand|gesture here know me pick
🧏*|deaf person|accessibility ear gesture hear|أذن أصم سماع صمم
🧏‍♂️*|deaf man|accessibility ear gesture hear|أصم رجل صمم
🧏‍♀️*|deaf woman|accessibility ear gesture hear|سيدة صماء صمم
🙇*|person bowing|apology ask beg favor forgive|آسف أسف أشخاص إشارة
🙇‍♂️*|man bowing|apology ask beg favor forgive|امتنان انحناء ركوع
🙇‍♀️*|woman bowing|apology ask beg favor forgive|أسف إشارة اعتذار اعتذر
🤦*|person facepalming|again bewilder disbelief exasperation no|أشخاص إحباط سخط صدمة
🤦‍♂️*|man facepalming|again bewilder disbelief exasperation no|أشخاص إحباط السخط رجل
🤦‍♀️*|woman facepalming|again bewilder disbelief exasperation no|أشخاص إحباط السخط امرأة
🤷*|person shrugging|doubt dunno guess idk ignorance|أشخاص احتمال جهل ربما
🤷‍♂️*|man shrugging|doubt dunno guess idk ignorance|أشخاص استهجان ربما
🤷‍♀️*|woman shrugging|doubt dunno guess idk ignorance|أشخاص استهجان امرأة ربما
🧑‍⚕️*|health worker|doctor healthcare nurse therapist|طبيب معالج ممرض
👨‍⚕️*|man health worker|doctor healthcare nurse therapist|دكتور رجل طبيب معالج
👩‍⚕️*|woman health worker|doctor healthcare nurse therapist|امرأة دكتورة طبيبة معالجة
🧑‍🎓*|student|graduate|خريج طالب طالِب
👨‍🎓*|man student|graduate|تلميذ خريج رجل طالب
👩‍🎓*|woman student|graduate|امرأة تخرج تلميذة خريجة
🧑‍🏫*|teacher|instructor lecturer professor|أستاذ مدرس معلم
👨‍🏫*|man teacher|instructor lecturer professor|أستاذ بروفسور رجل مدرس
👩‍🏫*|woman teacher|instructor lecturer professor|أستاذة امرأة سيدة مدرسة
🧑‍⚖️*|judge|justice law scales|عدالة عدل قاضي
👨‍⚖️*|man judge|justice law scales|رجل عدالة عدل قاض
👩‍⚖️*|woman judge|justice law scales|امرأة عدالة عدل قاضية
🧑‍🌾*|farmer|gardener rancher|فلاح مزارع مُزارع
👨‍🌾*|man farmer|gardener rancher|رجل فلاح مزارع
👩‍🌾*|woman farmer|gardener rancher|امرأة سيدة فلاحة مزارعة
🧑‍🍳*|cook|chef|شيف طاه طاهي طباخ
👨‍🍳*|man cook|chef|رجل شيف طاه طباخ
👩‍🍳*|woman cook|chef|أمرأة سيدة شيف طاهية
🧑‍🔧*|mechanic|electrician plumber tradesperson|تاجر حرفي سباك كهربائي
👨‍🔧*|man mechanic|electrician plumber tradesperson|حرفي سمكري سنغري سنكري
👩‍🔧*|woman mechanic|electrician plumber tradesperson|امرأة حرفية سمكرية سيدة
🧑‍🏭*|factory worker|assembly industrial|تجميع صناعة عامل مصنع
👨‍🏭*|man factory worker|assembly industrial|تجميع رجل صناعة عامل
👩‍🏭*|woman factory worker|assembly industrial|امرأة تجميع سيدة صناعة
🧑‍💼*|office worker|architect business manager white-collar|شركة مدير مهندس موظف
👨‍💼*|man office worker|architect business manager white-collar|رجل شركة مدير مكتب
👩‍💼*|woman office worker|architect business manager white-collar|امرأة سيدة شركة مديرة
🧑‍🔬*|scientist|biologist chemist engineer mathematician physicist|بيولوجي عالم عالِم فيزيائي
👨‍🔬*|man scientist|biologist chemist engineer mathematician physicist|بيولوجي رجل رياضي رياضيات
👩‍🔬*|woman scientist|biologist chemist engineer mathematician physicist|امرأة بيولوجية سيدة عالمة
🧑‍💻*|technologist|coder computer developer inventor software|تقني مبرمج
👨‍💻*|man technologist|coder computer developer inventor software|تقني رجل كمبيوتر مبتكر
👩‍💻*|woman technologist|coder computer developer inventor software|امرأة تقنية سيدة كمبيوتر
🧑‍🎤*|singer|actor entertainer rock rockstar star|استعراضي فنان مطرب مغني
👨‍🎤*|man singer|actor entertainer rock rockstar star|رجل روك مطرب مغني
👩‍🎤*|woman singer|actor entertainer rock rockstar star|امرأة سيدة مطربة مغنية
🧑‍🎨*|artist|palette|رسام فنان
👨‍🎨*|man artist|palette|ألوان باليت تلوين رجل
👩‍🎨*|woman artist|palette|ألوان امرأة رسامة سيدة
🧑‍✈️*|pilot|plane|ربان طائرة طيار
👨‍✈️*|man pilot|plane|رجل طيار كابتن كبتن
👩‍✈️*|woman pilot|plane|امرأة طيارة طيرجية كابتن
🧑‍🚀*|astronaut|rocket space|صاروخ
👨‍🚀*|man astronaut|rocket space|رجل صاروخ عالم فضاء
👩‍🚀*|woman astronaut|rocket space|امرأة سيدة فضاء
🧑‍🚒*|firefighter|firetruck|إطفائي
👨‍🚒*|man firefighter|firetruck|إطفاء اطفئجي اطفائية حريق
👩‍🚒*|woman firefighter|firetruck|إطفأجية إطفائية امرأة حريق
👮*|police officer|apprehend arrest citation cop law|أشخاص اعتقال القانون درك
👮‍♂️*|man police officer|apprehend arrest citation cop law|شرطة شرطي ضابط
👮‍♀️*|woman police officer|apprehend arrest citation cop law|أشخاص اعتقال القانون امرأة
🕵️*|detective|sleuth spy|جاسوس رجل عميل مباحث
🕵️‍♂️*|man detective|sleuth spy|مباحث محقّق
🕵️‍♀️*|woman detective|sleuth spy|امرأة بوليس جاسوسة جندرمة
💂*|guard|buckingham helmet london palace|بكنغهام حارس خفير خوذة
💂‍♂️*|man guard|buckingham helmet london palace|حارس خفير
💂‍♀️*|woman guard|buckingham helmet london palace|امرأة باكينغهام حارسة حرس
🥷*|ninja|assassin fight fighter hidden person|خفي شخص متخفٍ متخفي
👷*|construction worker|build fix hardhat hat man|أشخاص إصلاح بناء خوذة
👷‍♂️*|man construction worker|build fix hardhat hat rebuild|بناء تشييد عامل
👷‍♀️*|woman construction worker|build fix hardhat hat rebuild|امرأة بناء تشييد شغل
🫅*|person with crown|monarch noble regal royal royalty|تاج عرش ملك ملكة
🤴*|prince|crown fairy fairytale fantasy king|أمير برنس رجل سمو
👸*|princess|crown fairy fairytale fantasy queen|أشخاص أميرة تاج حدوتة
👳*|person wearing turban||أشخاص رجل شيخ عمامة
👳‍♂️*|man wearing turban||رجل عمامة
👳‍♀️*|woman wearing turban||امرأة سيدة عمامة
👲*|person with skullcap|Chinese gua guapi hat mao|أشخاص رجل قبعة قلنسوة
🧕*|woman with headscarf|bandana hijab kerchief mantilla tichel|حجاب متحجبة محجبة
🤵*|person in tuxedo|formal wedding|بدلة رجل زوج شخص
🤵‍♂️*|man in tuxedo|formal groom wedding|رجل
🤵‍♀️*|woman in tuxedo|formal wedding|امرأة
👰*|person with veil|wedding|أشخاص امرأة حجاب زفاف
👰‍♂️*|man with veil|wedding|رجل طرحة
👰‍♀️*|woman with veil|bride wedding|امرأة طرحة
🤰*|pregnant woman||امرأة بيبي حامل حبل
🫃*|pregnant man|belly bloated full overeat|بطن حامل ممتلئ منتفخ
🫄*|pregnant person|belly bloated full overeat stuffed|بطن حامل ممتلئ منتفخ
🤱*|breast-feeding|baby mom mother nursing woman|أم أمومة ترضيع رضاعة
👩‍🍼*|woman feeding baby|mom mother nanny newborn nursing|أمومة امرأة تغذية حليب
👨‍🍼*|man feeding baby|dad father nanny newborn nursing|أبوة أمومة تربية رجل
🧑‍🍼*|person feeding baby|nanny newborn nursing parent|أبوة أمومة تربية رضاعة
👼*|baby angel|church face fairy fairytale fantasy
🎅*|Santa Claus|celebration Christmas fairy fantasy father
🤶*|Mrs. Claus|celebration Christmas fairy fantasy holiday|أم سانتا كريسماس
🧑‍🎄*|Mx Claus|celebration Christmas fairy fantasy holiday
🦸*|superhero|good superpower
🦸‍♂️*|man superhero|good superpower|بطل رجل طيب
🦸‍♀️*|woman superhero|good heroine superpower|بطل بطلة سيدة طيب
🦹*|supervillain|bad criminal evil superpower|أشخاص إجرامي بطل جريمة
🦹‍♂️*|man supervillain|bad criminal evil superpower|جريمة رجل شر شرير
🦹‍♀️*|woman supervillain|bad criminal evil superpower|جريمة شر شريرة مجرمة
🧙*|mage|fantasy magic play sorcerer sorceress
🧙‍♂️*|man mage|fantasy magic play sorcerer sorceress|ساحر
🧙‍♀️*|woman mage|fantasy magic play sorcerer sorceress|ساحرة
🧚*|fairy|fairytale fantasy myth person pixie
🧚‍♂️*|man fairy|fairytale fantasy myth Oberon person|جنّي
🧚‍♀️*|woman fairy|fairytale fantasy myth person pixie|جنّية
🧛*|vampire|blood Dracula fangs halloween scary|أساطير أسنان أشخاص أنياب
🧛‍♂️*|man vampire|blood fangs halloween scary supernatural
🧛‍♀️*|woman vampire|blood fangs halloween scary supernatural
🧜*|merperson|creature fairytale folklore ocean sea|أشخاص حكايات حورية فولكلور
🧜‍♂️*|merman|creature fairytale folklore Neptune ocean
🧜‍♀️*|mermaid|creature fairytale folklore merwoman ocean
🧝*|elf|elves enchantment fantasy folklore magic|أساطير أشخاص إلف إيلف
🧝‍♂️*|man elf|elves enchantment fantasy folklore magic
🧝‍♀️*|woman elf|elves enchantment fantasy folklore magic
🧞|genie|djinn fantasy jinn lamp myth|أساطير أشخاص أمنيات جن
🧞‍♂️|man genie|djinn fantasy jinn lamp myth|مارد
🧞‍♀️|woman genie|djinn fantasy jinn lamp myth|ماردة
🧟|zombie|apocalypse dead halloween horror scary|أشخاص رعب زومبي مخيف
🧟‍♂️|man zombie|apocalypse dead halloween horror scary
🧟‍♀️|woman zombie|apocalypse dead halloween horror scary
🧌|troll|fairy fantasy monster tale trolling
💆*|person getting massage|face headache relax relaxing salon
💆‍♂️*|man getting massage|face headache relax relaxing salon
💆‍♀️*|woman getting massage|face headache relax relaxing salon|تدليك مساج
💇*|person getting haircut|barber beauty chop cosmetology groom
💇‍♂️*|man getting haircut|barber beauty chop cosmetology groom
💇‍♀️*|woman getting haircut|barber beauty chop cosmetology groom
🚶*|person walking|amble gait hike man pace
🚶‍♂️*|man walking|amble gait hike pace pedestrian|سائر ماشٍ مترجل
🚶‍♀️*|woman walking|amble gait hike pace pedestrian
🚶‍➡️*|person walking facing right
🚶‍♀️‍➡️*|woman walking facing right
🚶‍♂️‍➡️*|man walking facing right
🧍*|person standing
🧍‍♂️*|man standing||رجل واقف وقوف يقف
🧍‍♀️*|woman standing||تقف سيدة واقفة وقوف
🧎*|person kneeling|knees
🧎‍♂️*|man kneeling|knees|رجل ركبة ركبتان ركبتين
🧎‍♀️*|woman kneeling|knees|ركبة ركبتان ركبتين ركوع
🧎‍➡️*|person kneeling facing right
🧎‍♀️‍➡️*|woman kneeling facing right
🧎‍♂️‍➡️*|man kneeling facing right
🧑‍🦯*|person with white cane|accessibility blind probing|أعمى ضرير كفيف
🧑‍🦯‍➡️*|person with white cane facing right
👨‍🦯*|man with white cane|accessibility blind probing|أعمى إعاقة رجل شخص
👨‍🦯‍➡️*|man with white cane facing right
👩‍🦯*|woman with white cane|accessibility blind probing|أعمى سيدة شخص ضريرة
👩‍🦯‍➡️*|woman with white cane facing right
🧑‍🦼*|person in motorized wheelchair|accessibility
🧑‍🦼‍➡️*|person in motorized wheelchair facing right
👨‍🦼*|man in motorized wheelchair|accessibility|رجل شخص طب قعيد
👨‍🦼‍➡️*|man in motorized wheelchair facing right
👩‍🦼*|woman in motorized wheelchair|accessibility|سيدة شخص طب قعيدة
👩‍🦼‍➡️*|woman in motorized wheelchair facing right
🧑‍🦽*|person in manual wheelchair|accessibility
🧑‍🦽‍➡️*|person in manual wheelchair facing right
👨‍🦽*|man in manual wheelchair|accessibility|إعاقة رجل شخص قعيد
👨‍🦽‍➡️*|man in manual wheelchair facing right
👩‍🦽*|woman in manual wheelchair|accessibility|سيدة شخص قعيدة مقعدة
👩‍🦽‍➡️*|woman in manual wheelchair facing right
🏃*|person running|fast hurry marathon move quick|أشخاص جري حركة ركض
🏃‍♂️*|man running|fast hurry marathon move quick|راكض يجري يركض يعدو
🏃‍♀️*|woman running|fast hurry marathon move quick|آتية امرأة تجري تركض
🏃‍➡️*|person running facing right
🏃‍♀️‍➡️*|woman running facing right
🏃‍♂️‍➡️*|man running facing right
💃*|woman dancing|dance dancer elegant festive flair|أشخاص تنغو راقصة رقص
🕺*|man dancing|dance dancer elegant festive flair|أناقة أنيق تانغو راقص
🕴️*|person in suit levitating|business|أعمال بدلة رجل
👯|people with bunny ears|bestie bff counterpart dancer double|أشخاص احتفال امرأة توأم
👯‍♂️|men with bunny ears|bestie bff counterpart dancer double|أرنب أصدقاء توأم توم
👯‍♀️|women with bunny ears|bestie bff counterpart dancer double|حفل رقص
🧖*|person in steamy room|day luxurious pamper relax sauna|أشخاص استرخاء تجميل حمام
🧖‍♂️*|man in steamy room|day luxurious pamper relax sauna
🧖‍♀️*|woman in steamy room|day luxurious pamper relax sauna
🧗*|person climbing|climber mountain rock scale up|أشخاص تسلق جبال رياضة
🧗‍♂️*|man climbing|climber mountain rock scale up
🧗‍♀️*|woman climbing|climber mountain rock scale up
🤺|person fencing|fencer sword|رياضة سيف شخص مبارز
🏇*|horse racing|jockey racehorse riding sport
⛷️|skier|snow
🏂*|snowboarder|ski sport
🏌️*|person golfing|ball birdie caddy driving green
🏌️‍♂️*|man golfing|ball birdie caddy driving green|غولف
🏌️‍♀️*|woman golfing|ball birdie caddy driving green
🏄*|person surfing|beach ocean sport surfer swell
🏄‍♂️*|man surfing|beach ocean sport surfer swell|تزلج
🏄‍♀️*|woman surfing|beach ocean person sport surfer
🚣*|person rowing boat|canoe cruise fishing lake oar
🚣‍♂️*|man rowing boat|canoe cruise fishing lake oar|تجديف قارب
🚣‍♀️*|woman rowing boat|canoe cruise fishing lake oar
🏊*|person swimming|freestyle sport swimmer triathlon|أشخاص بحر رياضة سباح
🏊‍♂️*|man swimming|freestyle sport swimmer triathlon|سباح يسبح يعوم
🏊‍♀️*|woman swimming|freestyle sport swimmer triathlon|أمرأة تسبح تعوم رياضة
⛹️*|person bouncing ball|athletic basketball championship dribble net|أشخاص رياضة رياضي كرة
⛹️‍♂️*|man bouncing ball|athletic basketball championship dribble net|كرة
⛹️‍♀️*|woman bouncing ball|athletic basketball championship dribble net|باسكتبول رياضة شخص طابة
🏋️*|person lifting weights|barbell bodybuilder deadlift lifter powerlifting|أثقال أشخاص أوزان تمرين
🏋️‍♂️*|man lifting weights|barbell bodybuilder deadlift lifter powerlifting
🏋️‍♀️*|woman lifting weights|barbell bodybuilder deadlift lifter powerlifting|أثقال أوزان امرأة تمرين
🚴*|person biking|bicycle bicyclist bike cycle cyclist|أشخاص بيسيكليت دراجة رياضة
🚴‍♂️*|man biking|bicycle bicyclist bike cycle cyclist|دراج دراجة
🚴‍♀️*|woman biking|bicycle bicyclist bike cycle cyclist|بيسيكليت دراجة رياضة سباق
🚵*|person mountain biking|bicycle bicyclist bike cycle cyclist|أشخاص بيسيكليت جبال دراجة
🚵‍♂️*|man mountain biking|bicycle bicyclist bike cycle cyclist|جبال دراجة صعود
🚵‍♀️*|woman mountain biking|bicycle bicyclist bike cycle cyclist|جبال دراجة سيكل صعود
🤸*|person cartwheeling|active excited flip gymnastics happy|أشخاص جمباز رياضة سعيد
🤸‍♂️*|man cartwheeling|active excited flip gymnastics happy|أشخاص جمباز رجل رياضة
🤸‍♀️*|woman cartwheeling|active excited flip gymnastics happy|أشخاص الجمباز امرأة جمباز
🤼|people wrestling|combat duel grapple ring tournament|أشخاص حلبة رياضة شخص
🤼‍♂️|men wrestling|combat duel grapple ring tournament|أشخاص تعادل حلبة رجال
🤼‍♀️|women wrestling|combat duel grapple ring tournament|أشخاص بطولة تصارع حلبة
🤽*|person playing water polo|sport swimming waterpolo|أشخاص أنشطة رياضة سباحة
🤽‍♂️*|man playing water polo|sport swimming waterpolo|أشخاص أنشطة رجل رياضة
🤽‍♀️*|woman playing water polo|sport swimming waterpolo|أشخاص السباحة امرأة رياضة
🤾*|person playing handball|athletics catch chuck hurl lob|أشخاص رمي رياضة شخص
🤾‍♂️*|man playing handball|athletics catch chuck hurl lob|رجال رجل رياضة
🤾‍♀️*|woman playing handball|athletics catch chuck hurl lob|أشخاص التقاط الملعب امرأة
🤹*|person juggling|act balance balancing handle juggle|أشخاص إدارة بهلوان تعامل
🤹‍♂️*|man juggling|act balance balancing handle juggle|أشخاص إدارة تعامل تلاعب
🤹‍♀️*|woman juggling|act balance balancing handle juggle|امرأة خدع سيدة كرة
🧘*|person in lotus position|cross legged legs meditation peace|أشخاص استرخاء تأمل راحة
🧘‍♂️*|man in lotus position|cross legged legs meditation peace
🧘‍♀️*|woman in lotus position|cross legged legs meditation peace
🛀*|person taking bath|bathtub tub|استحمام بانيو دوش
🛌*|person in bed|bedtime good goodnight hotel nap|استلقاء اوتيل راحة فندق
🧑‍🤝‍🧑|people holding hands|bae bestie bff couple dating|أشخاص أيدي توأم زوجان
👭*|women holding hands|bae bestie bff couple dating|أخت أخوات امرأة امرأتان
👫*|woman and man holding hands|bae bestie bff couple dating|أشخاص أصدقاء إمرأة ثنائي
👬*|men holding hands|bae bestie bff boys brothers|أخ أصدقاء إخوة توأم
💏*|kiss|anniversary babe bae couple date
👩‍❤️‍💋‍👨|kiss: woman, man
👨‍❤️‍💋‍👨|kiss: man, man
👩‍❤️‍💋‍👩|kiss: woman, woman
💑*|couple with heart|anniversary babe bae dating kiss
👩‍❤️‍👨|couple with heart: woman, man
👨‍❤️‍👨|couple with heart: man, man
👩‍❤️‍👩|couple with heart: woman, woman
👨‍👩‍👦|family: man, woman, boy
👨‍👩‍👧|family: man, woman, girl
👨‍👩‍👧‍👦|family: man, woman, girl, boy
👨‍👩‍👦‍👦|family: man, woman, boy, boy
👨‍👩‍👧‍👧|family: man, woman, girl, girl
👨‍👨‍👦|family: man, man, boy
👨‍👨‍👧|family: man, man, girl
👨‍👨‍👧‍👦|family: man, man, girl, boy
👨‍👨‍👦‍👦|family: man, man, boy, boy
👨‍👨‍👧‍👧|family: man, man, girl, girl
👩‍👩‍👦|family: woman, woman, boy
👩‍👩‍👧|family: woman, woman, girl
👩‍👩‍👧‍👦|family: woman, woman, girl, boy
👩‍👩‍👦‍👦|family: woman, woman, boy, boy
👩‍👩‍👧‍👧|family: woman, woman, girl, girl
👨‍👦|family: man, boy
👨‍👦‍👦|family: man, boy, boy
👨‍👧|family: man, girl
👨‍👧‍👦|family: man, girl, boy
👨‍👧‍👧|family: man, girl, girl
👩‍👦|family: woman, boy
👩‍👦‍👦|family: woman, boy, boy
👩‍👧|family: woman, girl
👩‍👧‍👦|family: woman, girl, boy
👩‍👧‍👧|family: woman, girl, girl
🗣️|speaking head|face silhouette|تحدث حديث رأس صراخ
👤|bust in silhouette|mysterious shadow|أشخاص خفي شخص صورة
👥|busts in silhouette|bff everyone friend friends people
🫂|people hugging|comfort embrace farewell friendship goodbye|احتواء ترحيب توديع حب
👪|family|child|أب أسرة أشخاص أم
🧑‍🧑‍🧒|family: adult, adult, child||أب أسرة أم بالغ
🧑‍🧑‍🧒‍🧒|family: adult, adult, child, child||أب أخ أخت أسرة
🧑‍🧒|family: adult, child||أسرة بالغ طفل عائلة
🧑‍🧒‍🧒|family: adult, child, child||أسرة بالغ بالغة طفل
👣|footprints|barefoot clothing omw walk|أمشي تمشي جسم حافي
🫆|fingerprint|clue crime detective forensics identity|أمان بصمة هوية`],
  ["Animals & Nature", `🐵|monkey face|animal banana
🐒|monkey|animal banana
🦍|gorilla|animal
🦧|orangutan|animal ape monkey
🐶|dog face|adorbs animal pet puppies puppy
🐕|dog|animal animals dogs pet
🦮|guide dog|accessibility animal blind
🐕‍🦺|service dog|accessibility animal assistance
🐩|poodle|animal dog fluffy
🐺|wolf|animal face|حيوان ذئب وجه
🦊|fox|animal face
🦝|raccoon|animal curious sly
🐱|cat face|animal kitten kitty pet
🐈|cat|animal animals cats kitten pet
🐈‍⬛|black cat|animal feline halloween meow unlucky
🦁|lion|alpha animal face Leo mane
🐯|tiger face|animal big cat predator
🐅|tiger|animal big cat predator zoo
🐆|leopard|animal big cat predator zoo
🐴|horse face|animal dressage equine farm horses
🫎|moose|alces animal antlers elk mammal
🫏|donkey|animal ass burro hinny mammal
🐎|horse|animal equestrian farm racehorse racing
🦄|unicorn|face
🦓|zebra|animal stripe
🦌|deer|animal|حيوان غزال
🦬|bison|animal buffalo herd wisent
🐮|cow face|animal farm milk moo
🐂|ox|animal animals bull farm Taurus
🐃|water buffalo|animal zoo
🐄|cow|animal animals farm milk moo
🐷|pig face|animal bacon farm pork
🐖|pig|animal bacon farm pork sow
🐗|boar|animal pig
🐽|pig nose|animal face farm smell snout
🐏|ram|animal Aries horns male sheep|أبراج ابراج الأبراج برج
🐑|ewe|animal baa farm female fluffy|حيوان خاروف خراف خروف
🐐|goat|animal Capricorn farm milk zodiac|أبراج ابراج الأبراج برج
🐪|camel|animal desert dromedary hump one|بعير جمل حردبة حيوان
🐫|two-hump camel|animal bactrian desert|بعير حردبة حيوان سنام
🦙|llama|alpaca animal guanaco vicuña wool|ألباكا ألبكة الاباكا الفكونة
🦒|giraffe|animal spots|حيوان زرافة منقط نقط
🐘|elephant|animal|افريقيا حيوان خرطوم ضخم
🦣|mammoth|animal extinction large tusk wooly|أنياب حيوان صوف ضخم
🦏|rhinoceros|animal|حيوان رينو ضخم
🦛|hippopotamus|animal|برنيق حيوان هيبو
🐭|mouse face|animal|حيوان فأر فارة وجه
🐁|mouse|animal animals|جردون جرذ حيوان فأر
🐀|rat|animal|جردون جرذ حيوان فأر
🐹|hamster|animal face pet|حديقة حيوان فار همستر
🐰|rabbit face|animal bunny pet|أرنب أرنوب اسنان اليف
🐇|rabbit|animal bunny pet|أرنب أرنوب اليف حيوان
🐿️|chipmunk|animal squirrel|بلوط حيوان سنجاب
🦫|beaver|animal dam teeth|حيوان سد سمّور طبيعة
🦔|hedgehog|animal spiny|حيوان شائك شوك قنفد
🦇|bat|animal vampire|حيوان خفاش مصاص وطواط
🐻|bear|animal face grizzly growl honey|حيوان دب عسل وجه
🐻‍❄️|polar bear|animal arctic white|أبيض دب
🐨|koala|animal australia bear down face|استراليا حيوان دب كوالا
🐼|panda|animal bamboo face|بامبو باندا حيوان دب
🦥|sloth|lazy slow|الكسلان بطيء حيوان كسلان
🦦|otter|animal fishing playful|استرخاء حيوان حيوانات صيد
🦨|skunk|animal stink|حيوان سكنك ظربان مقرف
🦘|kangaroo|animal joey jump marsupial|أستراليا جراب جيب حيوان
🦡|badger|animal honey pester|الغرير حيوان غرير غريراء
🐾|paw prints|feet paws|آثار حوافر حيوان قوائم
🦃|turkey|bird gobble thanksgiving|حبش دجاح رومي كركرة
🐔|chicken|animal bird ornithology|حيوان دجاج دجاجة طائر
🐓|rooster|animal bird ornithology|حيوان ديك طائر طير
🐣|hatching chick|animal baby bird egg|بيضة حيوان صوص فقس
🐤|baby chick|animal bird ornithology|حيوان صوص طائر كتكوت
🐥|front-facing baby chick|animal bird newborn ornithology|بيبي رضيع صوص طائر
🐦|bird|animal ornithology|حيوان طائر طير عصفور
🐧|penguin|animal antarctica bird ornithology|بطريق جليد طائر قطب
🕊️|dove|bird fly ornithology peace|ترفرف حمامة زيتون سلام
🦅|eagle|animal bird ornithology|جوارح حيوان صحراء صقر
🦆|duck|animal bird ornithology|بطة حيوان طائر طير
🦢|swan|animal bird cygnet duckling ornithology|أوز أوزة إوز إوزة
🦉|owl|animal bird ornithology wise|بومة حكمة حكيم حيوان
🦤|dodo|animal bird extinction large ornithology|بطة حيوان ريش ضخم
🪶|feather|bird flight light plumage|تحليق حيوان خفيف ريشة
🦩|flamingo|animal bird flamboyant ornithology tropical|استوائي طائر طير فلامينجو
🦚|peacock|animal bird colorful ornithology ostentatious|الطاووس الطاووسة حيوان طائر
🦜|parrot|animal bird ornithology pirate talk|أصوات ألوان ببغاء بغبغان
🪽|wing|angelic ascend aviation bird fly|أساطير بريء جناح سماوي
🐦‍⬛|black bird|animal beak caw corvid crow|أسود حيوان صياح طائر
🪿|goose|animal bird duck flock fowl|إوز إوزّة بطة حيوان
🐦‍🔥|phoenix|ascend ascension emerge fantasy firebird|إحياء العنقاء خالد خيال
🐸|frog|animal face|اميرة حيوان ضفدع وجه
🐊|crocodile|animal zoo|تمساح حيوان فلوريدا
🐢|turtle|animal terrapin tortoise|حيوان زلحفة سلحفاة مزرعة
🦎|lizard|animal reptile|حيوان زواحف سحلية سقاية
🐍|snake|animal bearer Ophiuchus serpent zodiac|أبراج أفعة ابراج الأبراج
🐲|dragon face|animal fairy fairytale tale|اسطوري تنين حيوان خرافة
🐉|dragon|animal fairy fairytale knights tale|اخضر اسطوري تنين حدوتة
🦕|sauropod|brachiosaurus brontosaurus dinosaur diplodocus|برونتوزوروس حيوان ديناصور منقرض
🦖|T-Rex|dinosaur Tyrannosaurus|التيرانوصور ترايناصور حيوان ديناصور
🐳|spouting whale|animal beach face ocean|أبراج بحر برج حوت
🐋|whale|animal beach ocean|بحر حوت حيوان شاطىء
🐬|dolphin|animal beach flipper ocean|بحر حيوان دلفين دولفين
🦭|seal|animal lion ocean|حيوان طبيعة فقمة مائي
🐟|fish|animal dinner fishes fishing Pisces|اصطياد بحر برج حيوان
🐠|tropical fish|animal fishes|استوائي بحر حيوان ريف
🐡|blowfish|animal|بحر حيوان سمك سمكة
🦈|shark|animal fish|قرش محيط
🐙|octopus|animal creature ocean|أخطبوط حيوان محيط مخلوق
🐚|spiral shell|animal beach conch sea|بحر حيوان شاطىء صدفة
🪸|coral|change climate ocean reef sea|المحيط بحر مرجان
🪼|jellyfish|animal aquarium burn invertebrate life|ألم بحر بحري حيوان
🦀|crab|Cancer zodiac|أبراج بحر برج حيوان
🦞|lobster|animal bisque claws seafood|أكل استاكوزا البحر بيسك
🦐|shrimp|food shellfish small|أكل بحر جمبري حيوان
🦑|squid|animal food mollusk|أكل بحر حبار حيوان
🦪|oyster|diving pearl|بحر جندوفلي صدف صدفة
🐌|snail|animal escargot garden nature slug|بزاق بزاقة بزيق حلزون
🦋|butterfly|insect pretty|بابيون بستان جمال حشرة
🐛|bug|animal garden insect|بستان بق حديقة حشرة
🐜|ant|animal garden insect|بستان حديقة حشرة حيوان
🐝|honeybee|animal bumblebee insect nature spring|الربيع الطبيعة حشرة حيوان
🪲|beetle|animal bug insect|حشرة حيوان خنفساء طبيعة
🐞|lady beetle|animal garden insect ladybird ladybug|بستان حديقة حشرة خنفساء
🦗|cricket|animal bug grasshopper insect Orthoptera|جدجد جراد جندب حشرة
🪳|cockroach|animal insect pest|جدجد حشرة حيوان صرصور
🕷️|spider|animal insect|حشرة عنكبوت
🕸️|spider web||حشرة شبكة عنكبوت ويب
🦂|scorpion|Scorpius zodiac|أبراج الأبراج برج حشرة
🦟|mosquito|bite disease fever insect malaria|برغش بعوضة حشرة حمى
🪰|fly|animal disease insect maggot pest|باعوضة بعوضة حشرة حيوان
🪱|worm|animal annelid earthworm parasite|بريمة حشرة حيوان دودة
🦠|microbe|amoeba bacteria science virus|أميبا بكتيريا جراثيم جرثوم
💐|bouquet|anniversary birthday date flower love|احتفال ازهار بوكيه حب
🌸|cherry blossom|flower plant spring springtime|بستان جمال حديقة ربيع
💮|white flower||رمز زهور طابع
🪷|lotus|beauty Buddhism calm flower Hinduism
🏵️|rosette|plant|ميدالية نبات نيشان وردية
🌹|rose|beauty elegant flower love plant|احمر اناقة جمال جميل
🥀|wilted flower|dying|تموت ذابلة زهرة زوال
🌺|hibiscus|flower plant|بستان زهرة كركديه نبات
🌻|sunflower|outdoors plant|حديقة طبيعة نبات نزهة
🌼|blossom|buttercup dandelion flower plant|اصفر حديقة ديزي زهرة
🌷|tulip|blossom flower growth plant|اناقة بستان توليب زهرة
🪻|hyacinth|bloom bluebonnet flower indigo lavender|أرجواني إزهار ترمس تفتح
🌱|seedling|plant sapling sprout young|بستان تنبت حديقة زريعة
🪴|potted plant|decor grow house nurturing|إصيص ديكور رعاية زراعة
🌲|evergreen tree|christmas forest pine|شجرة صنوبر غابة نبات
🌳|deciduous tree|forest green habitat shedding|اخضرار تساقط خضار شجرة
🌴|palm tree|beach plant tropical|استوائي بحر شاطىء شجرة
🌵|cactus|desert drought nature plant|الطبيعة جفاف صبار صبيرة
🌾|sheaf of rice|ear grain grains plant|أرز حبوب رز زرع
🌿|herb|leaf plant|بستان عشب نبتة ورق
☘️|shamrock|irish plant|ايرلندي حظ شامروك نبات
🍀|four leaf clover|4 four-leaf irish lucky plant|4 أربعة ايرلندي باتريك
🍁|maple leaf|falling|خريف سقوط قيقب نبات
🍂|fallen leaf|autumn falling|خريف سقوط نبات ورقة
🍃|leaf fluttering in wind|blow|رياح ريح طبيعة نبات
🪹|empty nest|branch home nesting|بيت تعشيش طائر
🪺|nest with eggs|bird branch nesting|بيض تعشيش حمام طائر
🍄|mushroom|fungus toadstool|شومبنيو فطر مشروم
🪾|leafless tree|bare barren branches dead drought|الشتاء جرداء جفاف`],
  ["Food & Drink", `🍇|grapes|Dionysus fruit
🍈|melon|cantaloupe fruit
🍉|watermelon|fruit
🍊|tangerine|c citrus fruit nectarine orange
🍋|lemon|citrus fruit sour
🍋‍🟩|lime|acidity citrus cocktail fruit garnish
🍌|banana|fruit potassium
🍍|pineapple|colada fruit pina tropical
🥭|mango|food fruit tropical
🍎|red apple|diet food fruit health ripe
🍏|green apple|fruit
🍐|pear|fruit
🍑|peach|fruit
🍒|cherries|berries cherry fruit red
🍓|strawberry|fruit
🫐|blueberries|berry bilberry blueberry food fruit
🥝|kiwi fruit|food
🍅|tomato|food fruit vegetable
🫒|olive|food
🥥|coconut|colada palm piña
🥑|avocado|food fruit
🍆|eggplant|aubergine vegetable
🥔|potato|food vegetable
🥕|carrot|food vegetable
🌽|ear of corn|crops farm maize maze
🌶️|hot pepper
🫑|bell pepper|capsicum food vegetable
🥒|cucumber|food pickle vegetable
🥬|leafy green|bok burgers cabbage choy kale|أخضر برجر جرجير خس
🥦|broccoli|cabbage wild|بروكلي بروكولي
🧄|garlic|flavoring|أكل توم ثوم طعام
🧅|onion|flavoring|بصل بصلة بكاء خضراوات
🥜|peanuts|food vegetable|خضروات طعام فستق مكسرات
🫘|beans|food kidney legume small|بقول بقوليات طعام فاصوليا
🌰|chestnut|almond plant|كستنا كستناء كستنة لوز
🫚|ginger root|beer health herb natural spice|أعشاب بيرة توابل جذر
🫛|pea pod|beans beanstalk edamame legume soybean|إدامامي بازلاء بقلة بقوليات
🍄‍🟫|brown mushroom|food fungi fungus nature pizza|براعم خضروات طبيعي طعام
🫜|root vegetable|beet food garden radish salad|بنجر جذر حديقة خضراوات
🍞|bread|carbs food grain loaf restaurant|توست خبز رغيف عيش
🥐|croissant|bread breakfast crescent food french|خبز فرنسي كرواسون
🥖|baguette bread|food french|باجيت باغيت طعام
🫓|flatbread|arepa food gordita lavash naan|آريبا إفطار بيتا جائع
🥨|pretzel|convoluted twisted|بريتزل معرقل معقد ملتف
🥯|bagel|bakery bread breakfast schmear|أكل إفطار بايغل بيجل
🥞|pancakes|breakfast crêpe food hotcake|أكل بانكيك تحلاية حلا
🧇|waffle|breakfast indecisive iron|ترويقة حلوى حلويات طعام
🧀|cheese wedge||جبن جبنة
🍖|meat on bone||عضم عظم لحم
🍗|poultry leg|bone chicken drumstick hungry turkey|جوع جوعان جيعان حبش
🥩|cut of meat|chop lambchop porkchop red steak|ستيك لحم
🥓|bacon|breakfast food meat
🍔|hamburger|eat fast food hungry|برغر جوع جوعان جيعان
🍟|french fries|fast food
🍕|pizza|cheese food hungry pepperoni slice
🌭|hot dog|frankfurter hotdog sausage
🥪|sandwich|bread|خبز ساندوتش ساندويتش ساندويش
🌮|taco|mexican|أكل تاكو طعام مكسيكي
🌯|burrito|mexican wrap|أكل بوريتو سندويتش سندويش
🫔|tamale|food mexican pamonha wrapped|تامال جائع ساندوتش شطيرة
🥙|stuffed flatbread|falafel food gyro kebab|جيرو خبز رغيف شورما
🧆|falafel|chickpea meatball|حمص طعام طعمية فلافل
🥚|egg|breakfast food|أكل بيض طعام
🍳|cooking|breakfast easy egg fry frying|بيض ترويقة طبخ طهي
🥘|shallow pan of food|casserole paella|أكل بايلا طعام فايشة
🍲|pot of food|soup stew|أكل طعام طنجرة مطعم
🫕|fondue|cheese chocolate food melted pot|جبن حساء ذائب سائح
🥣|bowl with spoon|breakfast cereal congee oatmeal porridge|حساء شوربا شوربة فطور
🥗|green salad|food|أخضر أكل خضرا خضراء
🍿|popcorn|movie|بوشار ذرة فشار فوشار
🧈|butter|dairy|أكل ألبان جبن جبنة
🧂|salt|condiment flavor mad salty shaker|بهارات توابل حائر مالح
🥫|canned food||علب معلبات
🍱|bento box|food
🍘|rice cracker|food|أرز أكل رز طعام
🍙|rice ball|food Japanese|أرز أكل رز طعام
🍚|cooked rice|food|أرز أكل رز طعام
🍛|curry rice|food|أرز أكل رز طعام
🍜|steaming bowl|chopsticks food noodle pho ramen|أكل حساء رامن شوبستكس
🍝|spaghetti|food meatballs pasta restaurant|أكل إيطالي باستا سباغتي
🍠|roasted sweet potato|food|بطاطس مطعم
🍢|oden|food kebab restaurant seafood skewer|أودين كباب مشاوي مطعم
🍣|sushi|food|أكل سوشي طعام مطعم
🍤|fried shrimp|prawn tempura|تامبورا جمبري قريدس مطعم
🍥|fish cake with swirl|food pastry restaurant|أكل سمك طعام مأكولات
🥮|moon cake|autumn festival yuèbǐng
🍡|dango|dessert Japanese skewer stick sweet|حلو حلوى حلويات شيش
🥟|dumpling|empanada gyōza jiaozi pierogi potsticker|أكل إمبانادا زلابي زلابية
🥠|fortune cookie|prophecy
🥡|takeout box|chopsticks delivery food oyster pail|دليفري ديليفيري شوبستيكس
🍦|soft ice cream|dessert food icecream restaurant serve|بررد بوظة حلو حلويات
🍧|shaved ice|dessert restaurant sweet|بررد بوظة مطعم
🍨|ice cream|dessert food restaurant sweet|بارد برد بوظة حلو
🍩|doughnut|breakfast dessert donut food sweet
🍪|cookie|chip chocolate dessert sweet|حلو حلويات كعكة كوكي
🎂|birthday cake|bday celebration dessert happy pastry
🍰|shortcake|dessert pastry slice sweet|أكل تحلاية تورتة جاتو
🧁|cupcake|bakery dessert sprinkles sugar sweet|بهجة تحلية حلاوة حلو
🥧|pie|apple filling fruit meat pastry|حشوة حلويات فطيرة فواكه
🍫|chocolate bar|candy dessert halloween sweet tooth|حلو حلويات شوكولا شوكولاته
🍬|candy|cavities dessert halloween restaurant sweet|بونبون حلو حلوى حلويات
🍭|lollipop|candy dessert food restaurant sweet|حلاوة حلو حلويات سوسيت
🍮|custard|dessert pudding sweet|بودينغ حلويات كاسترد مطعم
🍯|honey pot|barrel bear food honeypot jar|أكل جرة حلو حلويات
🍼|baby bottle|babies birth born drink infant|بيبرونة بيبي حليب رضيع
🥛|glass of milk|drink|حليب شراب كوب لبن
☕|hot beverage|cafe caffeine chai coffee drink|بخار زهورات ساخن سخن
🫖|teapot|brew drink food|إبريق شاي شراب ضيافة
🍵|teacup without handle|beverage drink oolong|شاي شراب فنجان كاسة
🍶|sake|bar beverage bottle cup drink
🍾|bottle with popping cork|bar drink
🍷|wine glass|alcohol bar beverage booze club
🍸|cocktail glass|alcohol bar booze club drink
🍹|tropical drink|alcohol bar booze club cocktail
🍺|beer mug|alcohol ale bar booze drink|بار بيرة جعة شراب
🍻|clinking beer mugs|alcohol bar booze bottoms cheers|بار بيرة جعة شيرز
🥂|clinking glasses|celebrate drink
🥃|tumbler glass|liquor scotch shot whiskey whisky|كأس كباية كحول كوب
🫗|pouring liquid|accident drink empty glass oops|أوبس حادث سكب شراب
🥤|cup with straw|drink juice malt soda soft|صودا عصير ماء مشروب
🧋|bubble tea|boba food milk pearl|حليب شاليموه شاي شراب
🧃|beverage box|juice straw sweet|شاليموه شراب عصير كوب
🧉|mate|drink|بومبيجا جيربا شراب قرعة
🧊|ice|cold cube iceberg|أيس بارد برد ثلج
🥢|chopsticks|hashi jeotgarak kuaizi|سوشي شوبستيكس
🍽️|fork and knife with plate|cooking dinner eat|أكل سكين شوكة صحن
🍴|fork and knife|breakfast breaky cooking cutlery delicious|جائع جوع جوعان سكينة
🥄|spoon|eat tableware|أكل صفرة طعام ملعقة
🔪|kitchen knife|chef cooking hocho tool weapon|اداة حاد سكين شيف
🫙|jar|condiment container empty nothing sauce|برطمان تخزين حفظ طعام
🏺|amphora|Aquarius cooking drink jug tool|أداة اداة برج جرة`],
  ["Travel & Places", `🌍|globe showing Europe-Africa|earth world|أوروبا إفريقيا الأرض العالم
🌎|globe showing Americas|earth world|أمريكا أميركا الارض العالم
🌏|globe showing Asia-Australia|earth world|آسيا أرض أستراليا الأرض
🌐|globe with meridians|earth internet web world worldwide|الارض انترنت رمز نت
🗺️|world map||خريطة عالم
🗾|map of Japan||اليابان خريطة
🧭|compass|direction magnetic navigation orienteering|اتجاه بوصلة تخييم تنقل
🏔️|snow-capped mountain|cold|برد جبل جليد صقيع
⛰️|mountain||جبل
🌋|volcano|eruption mountain nature|انفجار بركان ثوران جبل
🗻|mount fuji|mountain nature|ثلج جبل طبيعة قمة
🏕️|camping||تخييم خيمة
🏖️|beach with umbrella||استجمام استرخاء بحر جزيرة
🏜️|desert||بادية صحراء
🏝️|desert island||تالا جزيرة صحراء نخلة
🏞️|national park||جنينة متنزه
🏟️|stadium||استاد مدرج ملعب
🏛️|classical building||أثر قديم كلاسيكي مبنى
🏗️|building construction|crane|إنشاء إنشاءات رافعة سقالات
🧱|brick|bricks clay mortar wall|أحجار أسمنت حائط حجارة
🪨|rock|boulder heavy solid stone tough|أماكن تضاريس ثقيل جلمود
🪵|wood|log lumber timber|أماكن تصحّر حطب خشب
🛖|hut|home house roundhouse shelter yurt|بيت سكن كوخ مأوى
🏘️|houses||بلدة بناء بيت منازل
🏚️|derelict house|home|حطام قديم مباني مشعور
🏠|house|building country heart home ranch|بيت ضاحية ضيعة فيلا
🏡|house with garden|building country heart home ranch|بيت حديقة ضيعة فيلا
🏢|office building|city cubical job|تجاري سنتر شغل عمل
🏣|Japanese post office|building|ارسال البريد بريد مبنى
🏤|post office|building European|اوروبي بريد
🏥|hospital|building doctor medicine|ادوية حكيم دكتور دواء
🏦|bank|building|بنك مال مبنى مصاري
🏨|hotel|building|اوتيل فندق مبنى مبيت
🏩|love hotel|building|حب فندق مبنى
🏪|convenience store|24 building hours|دكان كشك مبنى متجر
🏫|school|building|تعليم ثقافة مبنى مدرسة
🏬|department store|building|سوق
🏭|factory|building|مبنى مشغل مصنع
🏯|Japanese castle|building|قلعة مبنى
🏰|castle|building European|قصر قلعة مبنى
💒|wedding|chapel hitched nuptials romance|رومانس رومانسية رومنس زفاف
🗼|Tokyo tower||برج طوكيو مرتفع يابان
🗽|Statue of Liberty|new ny nyc york|الحرية تمثال حرية نيويورك
⛪|church|bless chapel Christian cross religion|كنيسة مبنى مسيحية
🕌|mosque|islam masjid Muslim religion|إسلام تراويح جامع دين
🛕|hindu temple||أماكن ديانة معبد هندوسي
🕍|synagogue|Jew Jewish judaism religion temple|دين معبد يهود يهودية
⛩️|shinto shrine|religion|دين شنتو ضريح
🕋|kaaba|hajj islam Muslim religion umrah|إسلام الكعبة حج دين
⛲|fountain||ماء مياه نافورة
⛺|tent|camping|تخييم خيمة كشاف مخيم
🌁|foggy||جبل ضباب طبيعة طقس
🌃|night with stars||طقس ليل مدينة نجوم
🏙️|cityscape||مباني مدينة
🌄|sunrise over mountains|morning|صباح طبيعة
🌅|sunrise|morning nature|شروق شمس صباح طبيعة
🌆|cityscape at dusk|building evening landscape sun sunset|غسق مساء
🌇|sunset|building dusk|غسق مدينة مغيب
🌉|bridge at night||جسر طقس ليل مساء
♨️|hot springs|hotsprings steaming|رمز ساخن عيون متبخر
🎠|carousel horse|entertainment|العاب ترفيه حصان
🛝|playground slide|amusement park playing sliding theme|تزحلق لعب ملعب
🎡|ferris wheel|amusement park theme|ترفيه تسلية حديقة
🎢|roller coaster|amusement park theme|ترفيه حديقة رعب قطار
💈|barber pole|cut fresh haircut shave|حلاق حلق شارة
🎪|circus tent||ترفيه خيمة سرك سيرك
🚂|locomotive|caboose engine railway steam train
🚃|railway car|electric train tram travel trolleybus
🚄|high-speed train|railway shinkansen
🚅|bullet train|high-speed nose railway shinkansen speed
🚆|train|arrived choo railway
🚇|metro|subway travel
🚈|light rail|arrived monorail railway
🚉|station|railway train
🚊|tram|trolleybus
🚝|monorail|vehicle
🚞|mountain railway|car trip
🚋|tram car|bus trolley trolleybus
🚌|bus|school vehicle
🚍|oncoming bus|cars
🚎|trolleybus|tram
🚐|minibus|drive van vehicle|باص حافلة ركوب فان
🚑|ambulance|emergency vehicle|إسعاف اومبلونس طارىء طوارىء
🚒|fire engine|truck|إطفاء حريق مركبة
🚓|police car|5–0 cops patrol|شرطة مركبة
🚔|oncoming police car||حاجز دورية شرطة مركبة
🚕|taxi|cab cabbie car drive vehicle|uber اوبر تاكسي سيرفيس
🚖|oncoming taxi|cab cabbie cars drove hail|تاكسي ركوب سيرفيس مركبة
🚗|automobile|car driving vehicle|ركوب سيارة قيادة مركبة
🚘|oncoming automobile|car cars drove vehicle|ركوب سيارة قيادة مركبة
🚙|sport utility vehicle|car drive recreational sportutility|تخييم رحلة سيارة عربية
🛻|pickup truck|automobile car flatbed pick-up transportation|سائق سفر سيارة شاحنة
🚚|delivery truck|car drive vehicle|توصيل دليفري ركوب شاحنة
🚛|articulated lorry|car drive move semi truck|انتقال بضائع شاحنة لوري
🚜|tractor|vehicle|تراكتور تركتور جرار زراعة
🏎️|racing car|zoom|سباق سيارة
🏍️|motorcycle|racing|دباب سباق سبق طقطاقي
🛵|motor scooter||سكوتر طقطاقي قيادة محرك
🦽|manual wheelchair|accessibility|اعاقة قعيد كرسي معاق
🦼|motorized wheelchair|accessibility|إعاقة
🛺|auto rickshaw|tuk|الهند تكتوك توكتوك ريكاشة
🚲|bicycle|bike class cycling cyclist gang|بسكلتة دراجة ركوب سيكل
🛴|kick scooter||ركل سكوتر
🛹|skateboard|skater wheels|تزحلق تزلج رياضة زحلقة
🛼|roller skate|blades skates sport|أماكن أنشطة باتيناج ترفيه
🚏|bus stop|busstop|حافلات سفر كاراج محطة
🛣️|motorway|highway road|اوتوستراد شارع طريق
🛤️|railway track|train|ترين قطار قطر
🛢️|oil drum||برميل زيت
⛽|fuel pump|diesel fuelpump gas gasoline station|بنزين بنزينة محطة وقود
🛞|wheel|car circle tire turn vehicle|إطار دائرة دوران سيارة
🚨|police car light|alarm alert beacon emergency revolving|انذار تنبيه حاجز ضوء
🚥|horizontal traffic light|intersection signal stop stoplight|مرور
🚦|vertical traffic light|drove intersection signal stop stoplight|سير ضوء مرور
🛑|stop sign|octagonal|توقف ستوب علامة
🚧|construction|barrier|إشارة إنشاء اشغال
⚓|anchor|ship tool|إشارة اداة سفينة مرساة
🛟|ring buoy|float life lifesaver preserver rescue|إنقاذ السلامة عوامة عوم
⛵|sailboat|resort sailing sea yacht|شخطورة قارب منتجع يخت
🛶|canoe|boat|زورق شخطورة قارب
🚤|speedboat|billionaire lake luxury millionaire summer|ابحار زورق سفر صبف
🛳️|passenger ship||راكب سفر سفينة مركبة
⛴️|ferry|boat passenger|زورق سفر سفينة عبّارة
🛥️|motor boat|motorboat|ابحار بخاري زورق مركب
🚢|ship|boat passenger travel|باخرة تايتنك سفر سفينة
✈️|airplane|aeroplane fly flying jet travel|اقلاع سفر طائرة طيارة
🛩️|small airplane|aeroplane|طائرة مركبة
🛫|airplane departure|aeroplane check-in departures|رحيل سفر طائرة مركبة
🛬|airplane arrival|aeroplane arrivals arriving landing|سفر طائرة طيارة مدرج
🪂|parachute|hang-glide parasail skydive|السماء باراشوت تحليق رياضة
💺|seat|chair|كرسي مقعد
🚁|helicopter|roflcopter travel vehicle|سفر طائرة مركبة نقل
🚟|suspension railway||ركوب مركبة معلقة
🚠|mountain cableway|gondola lift ski|تليفريك جبل سيارة قطار
🚡|aerial tramway|cable car gondola ropeway|تيليفريك غوندولا مركبة هوائي
🛰️|satellite|space|ستالايت ستلايت فضاء مركبة
🚀|rocket|launch rockets space travel|انطلاق سفر صاروخ فضاء
🛸|flying saucer|aliens extra terrestrial UFO|غريب فضاء
🛎️|bellhop bell|hotel|اوتيل جرس فندق مساعدة
🧳|luggage|bag packing roller suitcase travel|أمتعة تروللي تعبئة حقائب
⌛|hourglass done|sand time timer|تاريخ توقيت رمال رمل
⏳|hourglass not done|flowing hours sand timer waiting|موقت
⌚|watch|clock time|ساعة وقت
⏰|alarm clock|hours hrs late time waiting|انتظار ساعات ساعة منبه
⏱️|stopwatch|clock time|توقيت ساعة
⏲️|timer clock||توقيت ساعة مؤقت
🕰️|mantelpiece clock|time|توقيت ساعة وقت
🕛|twelve o’clock|12 12:00 time|12:00 الساعة الظهر توقيت
🕧|twelve-thirty|12 12:30 30 clock time|12:30 الساعة توقيت وقت
🕐|one o’clock|1 1:00 time|1:00 الواحدة توقيت ساعة
🕜|one-thirty|1 1:30 30 clock time|1 1:30 30 الساعة
🕑|two o’clock|2 2:00 time|2:00 الثانية الساعة
🕝|two-thirty|2 2:30 30 clock time|2:30 الساعة
🕒|three o’clock|3 3:00 time|3:00 الثالثة الساعة
🕞|three-thirty|3 3:30 30 clock time|٣:٣٠
🕓|four o’clock|4 4:00 time|4:00 الرابعة الساعة
🕟|four-thirty|30 4 4:30 clock time|4:30 الساعة توقيت وقت
🕔|five o’clock|5 5:00 time|5:00 الخامسة الساعة توقيت
🕠|five-thirty|30 5 5:30 clock time|5:30 الساعة وقت
🕕|six o’clock|6 6:00 time|٦ 6:00 السادسة الساعة
🕡|six-thirty|30 6 6:30 clock|6:30 الساعة توقيت وقت
🕖|seven o’clock|0 7 7:00|7:00 السابعة الساعة توقيت
🕢|seven-thirty|30 7 7:30 clock|7:30 الساعة توقيت وقت
🕗|eight o’clock|8 8:00 time|٨ 8:00 الثامنة الساعة
🕣|eight-thirty|30 8 8:30 clock time|7:30 ٨ 8:30 الساعة
🕘|nine o’clock|9 9:00 time|٩ 9:00 التاسعة الساعة
🕤|nine-thirty|30 9 9:30 clock time|9:30 الساعة
🕙|ten o’clock|0 10 10:00|10:00 الساعة العاشرة توقيت
🕥|ten-thirty|10 10:30 30 clock time|10:30 الساعة توقيت وقت
🕚|eleven o’clock|11 11:00 time|11:00 الساعة ساعة
🕦|eleven-thirty|11 11:30 30 clock time|11:30 الساعة توقيت وقت
🌑|new moon|dark space|طبيعة طقس فضاء قمر
🌒|waxing crescent moon|dreams space|طبيعة طقس فضاء قمر
🌓|first quarter moon|space|أول تربيع طبيعة طقس
🌔|waxing gibbous moon|space|طبيعة طقس فضاء قمر
🌕|full moon|space|بدر طبيعة طقس فضاء
🌖|waning gibbous moon|space|أحدب تضاءل طقس فضاء
🌗|last quarter moon|space|تربيع طبيعة طقس فضاء
🌘|waning crescent moon|space|طقس فضاء قمر متناقص
🌙|crescent moon|ramadan space|الهلال رمضان طقس فضاء
🌚|new moon face|space|طقس فضاء قمر وجه
🌛|first quarter moon face|space|أول بدر تربيع طقس
🌜|last quarter moon face|dreams|تربيع حلم طقس فضا
🌡️|thermometer|weather|ترمومتر طقس
☀️|sun|bright rays space sunny weather|أشعة ساطعة شمس طبيعة
🌝|full moon face|bright|بدر ساطعة طقس فضاء
🌞|sun with face|beach bright day heat shine|حرارة ساطع شاطىء شمس
🪐|ringed planet|saturn saturnine|أماكن الفضاء زحل فضائي
⭐|star|astronomy medium stars white|فلك نجم نجمة نجوم
🌟|glowing star|glittery night shining sparkle|إشراق ربح زهو سطوع
🌠|shooting star|falling night space|انطلاق سقوط شهاب طبيعة
🌌|milky way|space|طبيعة فضاء مجرة نجوم
☁️|cloud|weather|سحابة طبيعة طقس غمامة
⛅|sun behind cloud|cloudy weather|سحابة شمس طبيعة غيمة
⛈️|cloud with lightning and rain|thunder thunderstorm|برق رعد سحابة شتاء
🌤️|sun behind small cloud|weather|سحاب شمس طبيعة طقس
🌥️|sun behind large cloud|weather|سحابة شمس طقس غمامة
🌦️|sun behind rain cloud|weather|سحب شتاء شمس طقس
🌧️|cloud with rain|weather|سحب طبيعة طقس غمامة
🌨️|cloud with snow|cold weather|بارد بلوري ثلج سحابة
🌩️|cloud with lightning|weather|برق رعد سحابة طقس
🌪️|tornado|cloud weather whirlwind|إعصار سحابة طبيعة طقس
🌫️|fog|cloud weather|رمادي سحاب سحب ضباب
🌬️|wind face|blow cloud|رياح سحاب طقس هبوب
🌀|cyclone|dizzy hurricane twister typhoon weather|إعصار التيفون تيفون دوار
🌈|rainbow|gay genderqueer glbt glbtq lesbian
🌂|closed umbrella|clothing rain|أمطار شتاء شتي شمسية
☂️|umbrella|clothing rain|شتاء شتي شمسية طقس
☔|umbrella with rain drops|clothing weather|تمطر شتاء شتي شمسة
⛱️|umbrella on ground|rain sun|شمس طقس مطر مظلة
⚡|high voltage|danger electric electricity lightning nature|إشارة برق خطر صاعقة
❄️|snowflake|cold weather|بارد ثلج صقيع طبيعة
☃️|snowman|cold|برد جليد جمدة صقيع
⛄|snowman without snow|cold|برد ثلج صقيع مثلج
☄️|comet|space|شهاب طبيعة فضاء محرق
🔥|fire|af burn flame hot lit|تاجج حريق ساخن شوب
💧|droplet|cold comic nature sad sweat|حزن دمع طبيعة طقس
🌊|water wave|nature ocean surf surfer surfing|امواج طبيعة طقس ماء`],
  ["Activities", `🎃|jack-o-lantern|celebration halloween pumpkin|قرع هالوين هالويين
🎄|Christmas tree|celebration
🎆|fireworks|boom celebration entertainment yolo
🎇|sparkler|boom celebration fireworks
🧨|firecracker|dynamite explosive fireworks light pop|احتفال انفجار بهجة تفجير
✨|sparkles|* magic star
🎈|balloon|birthday celebrate celebration
🎉|party popper|awesome birthday celebrate celebration excited
🎊|confetti ball|celebrate celebration party woohoo
🎋|tanabata tree|banner celebration Japanese
🎍|pine decoration|bamboo celebration Japanese plant
🎎|Japanese dolls|celebration festival
🎏|carp streamer|celebration
🎐|wind chime|bell celebration
🎑|moon viewing ceremony|celebration
🧧|red envelope|gift good hóngbāo lai luck|أموال ثروة ثري حظ
🎀|ribbon|celebration
🎁|wrapped gift|birthday bow box celebration christmas
🎗️|reminder ribbon|celebration
🎟️|admission tickets
🎫|ticket|admission stub
🎖️|military medal|award celebration
🏆|trophy|champion champs prize slay sport
🏅|sports medal|award gold winner
🥇|1st place medal|first gold
🥈|2nd place medal|second silver
🥉|3rd place medal|bronze third|٣ برونزية ثالث ميدالية
⚽|soccer ball|football futbol sport|جول طابة غول فوتبول
⚾|baseball|sport|بيسبول رياضة طابة كرة
🥎|softball|glove sports underarm|تنس سوفتبول طابة قفاز
🏀|basketball|hoop sport|باسكتبول رياضة كرة
🏐|volleyball|game|كرة لعب
🏈|american football|bowl sport super|رياضة طابة كرة
🏉|rugby football|sport|رجبي رغبي روجبي رياضة
🎾|tennis|ball racquet sport|تنس رياضة طابة كرة
🥏|flying disc|ultimate|رياضة صحن فائق فريزبي
🎳|bowling|ball game sport strike|بولينغ رياضة طابة كرة
🏏|cricket game|ball bat|رياضة كرة كريكيت لعبة
🏑|field hockey|ball game stick|رياضة طابة عصا كرة
🏒|ice hockey|game puck stick|ثلج جليد رياضة عصا
🥍|lacrosse|ball goal sports stick|تانس خشبة رياضة طابة
🏓|ping pong|ball bat game paddle pingpong|تنس رياضة ضرب طاولة
🏸|badminton|birdie game racquet shuttlecock|بدمنتن راكيت رياضة ريشة
🥊|boxing glove||بوكس رياضة قفاز كف
🥋|martial arts uniform|judo karate taekwondo|تايكوندو جودو رياضة زي
🥅|goal net||جول رياضة شبكة غول
⛳|flag in hole|golf sport|جولف حفرة رياضة غولف
⛸️|ice skate|skating|تزلج ثلج جليد رياضة
🎣|fishing pole|entertainment sport|استجمام ترفيه رياضة سمك
🤿|diving mask|scuba snorkeling|أداة سباحة سكوبا سنوركلينج
🎽|running shirt|athletics sash|جري ركض رياضة عدو
🎿|skis|snow sport|تزلج ثلج رياضة سكي
🛷|sled|luge sledge sleigh snow toboggan|تزلج ثلج مزلاج مزلجة
🥌|curling stone|game rock|رياضة صخرة كيرلنغ مباراة
🎯|bullseye|dart direct entertainment game hit|إصابة صابها لعبة مباشر
🪀|yo-yo|fluctuate toy|أطفال تأرجح كلات لعبة
🪁|kite|fly soar|العاب تحليق طيارة طيران
🔫|water pistol|gun handgun revolver tool weapon|اداة طبنجة فرد لعبة
🎱|pool 8 ball|8ball billiard eight game|٨ بلياردو بيليار بيلياردو
🔮|crystal ball|fairy fairytale fantasy fortune future
🪄|magic wand|magician witch wizard|أشياء أنشطة تعويذة ساحر
🎮|video game|controller entertainment|ألعاب جويستك
🕹️|joystick|game video videogame|لعبة
🎰|slot machine|casino gamble gambling game slots
🎲|game die|dice entertainment|زهر لعبة نرد
🧩|puzzle piece|clue interlocking jigsaw|أحجية بازل تحدي تداخل
🧸|teddy bear|plaything plush stuffed toy|تيدي دب دبدوب دبوب
🪅|piñata|candy celebrate celebration cinco de|أشياء أنشطة احتفال بنياتا
🪩|mirror ball|dance disco glitter party
🪆|nesting dolls|babooshka baboushka babushka matryoshka russia|أنشطة دمية روسيا عروسة
♠️|spade suit|card game|بطاقة رمز كرت كوتشينة
♥️|heart suit|card emotion game hearts|رمز قلب قلوب كوتشينة
♦️|diamond suit|card game|بطاقة رمز لعب ماسة
♣️|club suit|card clubs game|أوراق رمز سباتي شجرة
♟️|chess pawn|dupe expendable|بيدق جندي شطرنج ضعيف
🃏|joker|card game wildcard|أوراق جوكر لعبة ورقة
🀄|mahjong red dragon|game|تنين رمز لعبة
🎴|flower playing cards|game Japanese|ياباني
🎭|performing arts|actor actress entertainment mask theater|بربارا ترفيه تمثيل شيكسبير
🖼️|framed picture|art museum painting|إطار رسم صورة غاليري
🎨|artist palette|artsy arty colorful creative entertainment|ألوان باليت تلوين رسام
🧵|thread|needle sewing spool string
🪡|sewing needle|embroidery stitches sutures tailoring thread
🧶|yarn|ball crochet knit|حياكة خياطة خيط دوبار
🪢|knot|cord rope tangled tie twine`],
  ["Objects", `👓|glasses|clothing eye eyeglasses eyewear
🕶️|sunglasses|dark eye eyewear
🥽|goggles|dive eye protection scuba swimming|حماية سباح سباحة سنوركلينج
🥼|lab coat|clothes doctor dr experiment jacket|بالطو تجارب تجربة ثوب
🦺|safety vest|emergency|أمان ثياب سترة سلامة
👔|necktie|clothing employed serious shirt|تياب ثياب جاد قميص
👕|t-shirt|blue casual clothes clothing collar|تسوق تياب ثياب شوبينغ
👖|jeans|blue casual clothes clothing denim|بنطال بنطلون تسوق تياب
🧣|scarf|bundle cold neck up|برد دافئ شال عنق
🧤|gloves|hand|قفّازان كف يد
🧥|coat|brr bundle cold jacket up
🧦|socks|stocking|جرابات جوارب جورب شرابات
👗|dress|clothes clothing dressed fancy shopping|تسوق تياب ثياب شوبينغ
👘|kimono|clothing comfortable|تياب ثياب فستان كيمونو
🥻|sari|clothing dress|أزياء ثياب ساري فستان
🩱|one-piece swimsuit|bathing|بحر ثياب مايوه ملابس
🩲|briefs|bathing one-piece suit swimsuit underwear|ثياب سروال كيلوت مايوه
🩳|shorts|bathing pants suit swimsuit underwear|ثياب شورت مايوه
👙|bikini|bathing beach clothing pool suit|بحر بيكيني تياب ثياب
👚|woman’s clothes|blouse clothing collar dress dressed|إمرأة تسوق تياب ثياب
🪭|folding hand fan|clack clap cool cooling dance|تبريد تهوية حر خجل
👛|purse|clothes clothing coin dress fancy|تسوق جزدان شنطة شوبينغ
👜|handbag|clothes clothing dress lady purse|تبضع جزدان حقيبة شراء
👝|clutch bag|clothes clothing dress handbag pouch|جزدان حقيبة شنطة ملابس
🛍️|shopping bags|hotel|اوتيل تسوق حقيبة شراء
🎒|backpack|backpacking bag bookbag education rucksack|تعليم دراسة شنطة علم
🩴|thong sandal|beach flip flop sandals shoe|أشياء بإصبع حذاء صنادل
👞|man’s shoe|brown clothes clothing feet foot|تسوق ثياب جزمة حذاء
👟|running shoe|athletic clothes clothing fast kick|تسوق ثياب جري حذاء
🥾|hiking boot|backpacking brown camping outdoors shoe|أحذية بوت تخييم جِزم
🥿|flat shoe|ballet comfy flats slip-on slipper|باليرينا جزمة خف خفان
👠|high-heeled shoe|clothes clothing dress fashion heels|أحمر ثياب حذاء ستيليتو
👡|woman’s sandal|clothing shoe|امرأة حذاء ستاتي سرماية
🩰|ballet shoes|dance|أحذية باليرينا باليه حذاء
👢|woman’s boot|clothes clothing dress shoe shoes|بوتس ثياب حذاء ملابس
🪮|hair pick|Afro comb groom|أفرو تصفيف شعر كثافة
👑|crown|clothing family king medieval queen|تاج ملابس ملك ملكي
👒|woman’s hat|clothes clothing garden hats party|امرأة برنيطة سيدة قبعة
🎩|top hat|clothes clothing fancy formal magic|برنيطة ترفيه سحر قبعة
🎓|graduation cap|celebration clothing education hat scholar|احتفال تخرج تعليم قبعة
🧢|billed cap|baseball bent dad hat|طاقية قبعة كاب كاسكيت
🪖|military helmet|army soldier war warrior|أشياء جندي جيش خوذة
⛑️|rescue worker’s helmet|aid cross face hat
📿|prayer beads|clothing necklace religion|تسبيح خرز دين صلاة
💄|lipstick|cosmetics date makeup|أحمر تجميل حمرة روج
💍|ring|diamond engaged engagement married romance|ألماس بتتجوزيني براق تجوزني
💎|gem stone|diamond engagement jewel money romance|الماسة جوهرة خطوبة رومانس
🔇|muted speaker|quiet silent sound|تسكيت تصميت رمز سبيكر
🔈|speaker low volume|soft sound
🔉|speaker medium volume|sound
🔊|speaker high volume|loud music sound
📢|loudspeaker|address communication public sound
📣|megaphone|cheering sound
📯|postal horn
🔔|bell|break church sound
🔕|bell with slash|forbidden mute no not prohibited
🎼|musical score|note
🎵|musical note|sound
🎶|musical notes|sound
🎙️|studio microphone|music
🎚️|level slider|music
🎛️|control knobs|music
🎤|microphone|karaoke music sing sound
🎧|headphone|earbud sound
📻|radio|entertainment tbt video
🎷|saxophone|instrument music|آلة ساكسفون موسيقى
🪗|accordion|box concertina instrument music squeeze
🎸|guitar|instrument music strat
🎹|musical keyboard|instrument piano|بيانو عزف موسيقى
🎺|trumpet|instrument music|ترومبت عزف موسيقى
🎻|violin|instrument music
🪕|banjo|music stringed
🥁|drum|drumsticks music
🪘|long drum|beat conga instrument rhythm
🪇|maracas|cha dance instrument music party|حفلة خشخيشة دق رجّاجة
🪈|flute|band fife flautist instrument marching|أوركسترا عزف فلوت قصبة
🪉|harp|cupid instrument love music orchestra|آلة أوركسترا قيثارة كيوبيد
📱|mobile phone|cell communication telephone|تليفون خلوي محمول موبايل
📲|mobile phone with arrow|build call cell communication receive|تليفون تواصل خلوي سليلور
☎️|telephone||تليفون هاتف
📞|telephone receiver|communication voip|تليفون تواصل هاتف
📟|pager|communication|بيجر تواصل
📠|fax machine|communication|تلفاكس تواصل فاكس ماكنة
🔋|battery||بطارية طاقة
🪫|low battery|drained electronic energy power|إلكتروني بطارية مُستنزَف
🔌|electric plug|electricity|بريز كهرباء
💻|laptop|computer office pc personal|pc حاسوب شخصي كمبيوتر
🖥️|desktop computer|monitor|ايكران ايكرون سكرين كمبيوتر
🖨️|printer|computer|برنتر طابعة كمبيوتر
⌨️|keyboard|computer|ازرار الكمبيوتر كمبيوتر كومبيوتر
🖱️|computer mouse||3 ثلاثة زر فارة
🖲️|trackball|computer|فارة كمبيوتر كومبيوتر ماوس
💽|computer disk|minidisk optical|بصري قرص كمبيوتر كومبيوتر
💾|floppy disk|computer|فلوبي قرص
💿|optical disk|blu-ray CD computer dvd|bluray cd dvd قرص
📀|dvd|Blu-ray cd computer disk optical|cd dvd بصري ديسك
🧮|abacus|calculation calculator|أباكوس تعداد حاسبة حساب
🎥|movie camera|bollywood cinema film hollywood record|تسجيل سينما فيلم كاميرا
🎞️|film frames|cinema movie|إطارات سينما فيلم
📽️|film projector|cinema movie video|أفلام بروجكتور سينما عارض
🎬|clapper board|action movie|أكشون أكشيون ترفيه فيلم
📺|television|tv video|تلفزيون تليفزيون سهرة فيديو
📷|camera|photo selfie snap tbt trip|التقاط انستاغرام تصوير سلفي
📸|camera with flash|video|تصوير فلاش فيديو كاميرا
📹|video camera|camcorder tbt|ذكريات فيديو كاميرا
📼|videocassette|old school tape vcr vhs|vcr شريط فيديو
🔍|magnifying glass tilted left|lab left-pointing science search tool|بحث تكبير عدسة علم
🔎|magnifying glass tilted right|contact lab right-pointing science search|اداة بحث عدسة علم
🕯️|candle|light|اضاءة سلام شمعة ضوء
💡|light bulb|comic electric idea|فكرة كهرباء
🔦|flashlight|electric tool torch|اداة الكتريك ضوء كشاف
🏮|red paper lantern|bar light restaurant|إزاكايا بار ضوء فانوس
🪔|diya lamp|light oil|أداة إضاءة زيت سراج
📔|notebook with decorative cover|decorated education school writing|تعليم غلاف مدرسة
📕|closed book|education|تعليم ثقافة دراسة كتاب
📖|open book|education fantasy knowledge library novels|امتحانات دراسة علم قراءة
📗|green book|education fantasy library reading|تعلم تعليم دراسة قراءة
📘|blue book|education fantasy library reading|أزرق تعليم دراسة قراءة
📙|orange book|education fantasy library reading|تعليم دراسة قراءة كتاب
📚|books|education fantasy knowledge library novels|امتحانات تعليم جامعة دراسة
📓|notebook||دفتر
📒|ledger|notebook|دفتر ملاحظات
📃|page with curl|document paper|صحيفة صفحة مستند
📜|scroll|paper|تاريخ رسالة مخطوطة ورقة
📄|page facing up|document paper|أعلى صفحة فوق مستند
📰|newspaper|communication|أخبار جريدة صحافة صحيفة
🗞️|rolled-up newspaper||أخبار اخبار جريدة صحيفة
📑|bookmark tabs|marker|تبويب علامة لصاقة مؤشر
🔖|bookmark||علامة
🏷️|label|tag|تاغ تاق تيكيت علامة
💰|money bag|bank bet billion cash cost|أموال احتياط بنك دراهم
🪙|coin|dollar euro gold metal money|أشياء ثري ذهب فضة
💴|yen banknote|bill currency money|أموال بانكنوت بنك عملة
💵|dollar banknote|bill currency money|أموال بنك بنكنوت دولار
💶|euro banknote|100 bill currency money rich|١٠٠ أموال اموال بانكنوت
💷|pound banknote|bill billion cash currency money|أموال اموال بانكنوت باوند
💸|money with wings|bank banknote bill billion cash|أموال بليون دولار طائر
💳|credit card|bank cash charge money pay|بطاقة بنك دفع كاش
🧾|receipt|accounting bookkeeping evidence invoice proof|إثبات إيصال برهان حساب
💹|chart increasing with yen|bank currency graph growth market|ارتفاع اسهم اقتصاد انتاج
✉️|envelope|e-mail email letter|ايميل رسالة ظرف
📧|e-mail|email letter|ايميل بريد تواصل خطاب
📨|incoming envelope|delivering e-mail email letter mail|ايميل بريد تواصل توصيل
📩|envelope with arrow|communication down e-mail email letter|ايميل بريد تواصل خطاب
📤|outbox tray|email letter mail sent|ايميل بريد تواصل جارور
📥|inbox tray|email letter mail receive zero|ايميل بريد تواصل جارور
📦|package|box communication delivery parcel shipping|بريد بضائع تسليم حزمة
📫|closed mailbox with raised flag|communication postbox|بريد مغلق
📪|closed mailbox with lowered flag|postbox|بريد مغلق
📬|open mailbox with raised flag|postbox|بريد مفتوح
📭|open mailbox with lowered flag|postbox|بريد مفتوح
📮|postbox|mail mailbox|بريد
🗳️|ballot box with ballot||اقتراع انتخابات صندوق
✏️|pencil||تدوين رصاص قلم كتابة
✒️|black nib|pen|خط ستيلو سن قلم
🖋️|fountain pen||حبر ستيلو قلم كتابة
🖊️|pen|ballpoint|جاف حبر قلم
🖌️|paintbrush|painting|تلوين رسم
🖍️|crayon
📝|memo|communication media notes pencil|تدوين تذكير تواصل مذكرة
💼|briefcase|office|حقيبة شنطة مكتب
📁|file folder||فولدر مجلد ملف
📂|open file folder||فولدر مجلد مفتوح ملف
🗂️|card index dividers||بطاقة ترتيب حواجز فهرسة
📅|calendar|date|تقويم رزنامة روزنامة
📆|tear-off calendar||رزنامة روزنامة
🗒️|spiral notepad||حلزوني ملاحظة ورقة
🗓️|spiral calendar|pad|تقويم حلزوني رزنامة ورقة
📇|card index|old rolodex school|فهرس كارت
📈|chart increasing|data graph growth right trend|احصائيات ارتفاع بيانات زيادة
📉|chart decreasing|data down downward graph negative|احصائيات انخفاض بيانات تراجع
📊|bar chart|data graph|احصائيات بيانات تخطيط مخطط
📋|clipboard|do list notes|لائحة ليسته مشبك
📌|pushpin|collage|تثبيت دبوس
📍|round pushpin|location map|تثبيت دبوس مشبك موقع
📎|paperclip||اتاش مشبك
🖇️|linked paperclips||أوراق اتاش مشبك
📏|straight ruler|angle edge math straightedge|مسطرة
📐|triangular ruler|angle math set slide triangle|حساب رياضيات مثلث مسطرة
✂️|scissors|cut cutting paper tool|أداة اداة قص مقص
🗃️|card file box||بطاقة صندوق ملف
🗄️|file cabinet|filing paper|توثيق جارور جوارير خزانة
🗑️|wastebasket|can garbage trash|سلة مهملات نفايات
🔒|locked|closed private|خاص سري قفل مغلق
🔓|unlocked|cracked open|فتح قفل
🔏|locked with pen|ink nib privacy|حبر خصوصية سرية
🔐|locked with key|bike closed secure|آمن امن مفتاح
🔑|key|keys lock major password unlock|فتح قفل مفتاح
🗝️|old key|clue lock|فكرة قديم قفل لغز
🔨|hammer|home improvement repairs tool|اداة اصلاح تصليح شاكوش
🪓|axe|chop hatchet split wood|أداة أدوات بلطة تقسيم
⛏️|pick|hammer mining tool|أداة اداة تنقيب شاكوش
⚒️|hammer and pick|tool|أداة ثقب دق شاكوش
🛠️|hammer and wrench|spanner tool|أداة اداة شاكوش مفتاح
🗡️|dagger|knife weapon|خنجر سكين سلاح سيف
⚔️|crossed swords|weapon|سلاح سيفان معقوق
💣|bomb|boom comic dangerous explosion hot|انفجار بووم خطر رعب
🪃|boomerang|rebound repercussion weapon|أداة أستراليا أشياء ارتداد
🏹|bow and arrow|archer archery Sagittarius tool weapon|برج رامي سلاح سهم
🛡️|shield|weapon|حماية درع سلاح
🪚|carpentry saw|carpenter cut lumber tool trim|أداة أشياء خشب قطع
🔧|wrench|home improvement spanner tool|اداة رانش رنش عدة
🪛|screwdriver|flathead handy tool|أداة أشياء إصلاح براغي
🔩|nut and bolt|home improvement tool|اصلاح برغي تصليح صامولة
⚙️|gear|cog cogwheel tool|أداة اعدادات بكرة ترس
🗜️|clamp|compress tool vice|أداة سنكري ضغط ملزمة
⚖️|balance scale|justice Libra scales tool weight|أداة برج توازن عدالة
🦯|white cane|accessibility blind probing|أداة أعمى ضرير كفيف
🔗|link|links|حلقتان ربط روابط لينك
⛓️‍💥|broken chain|break breaking cuffs freedom
⛓️|chains||جنزير سلاسل سلسلة
🪝|hook|catch crook curve ensnare point|أداة أشياء إبزيم إلتقاط
🧰|toolbox|chest mechanic red|أداة أدراج أدوات صدر
🧲|magnet|attraction horseshoe magnetic negative positive|U جاذبية جذب حدوة
🪜|ladder|climb rung step|أشياء تسلق درج سلّم
🪏|shovel|bury dig garden hole plant|جاروف حفر حفرة رفش
⚗️|alembic|chemistry tool|أداة أمبيق اداة انبيق
🧪|test tube|chemist chemistry experiment lab science|أنبوب أنبوبة تجارب تجربة
🧫|petri dish|bacteria biologist biology culture lab|أحياء أحيائي باكتيريا بكتيريا
🧬|dna|biologist evolution gene genetics life|dna أحيائي الجينوم الحياة
🔬|microscope|experiment lab science tool|أداة بحث تجارب طب
🔭|telescope|contact extraterrestrial science tool|أداة تليسكوب سماء علم
📡|satellite antenna|aliens contact dish science|تواصل دش ساتلايت ستلايت
💉|syringe|doctor flu medicine needle shot|إبرة ابرة تلقيح جريب
🩸|drop of blood|bleed donation injury medicine menstruation|جرح حيض طب طمث
💊|pill|doctor drugs medicated medicine pills|التهاب انتيبيوتيك جرعة حبوب
🩹|adhesive bandage||ألم إصابة جرح طب
🩼|crutch|aid cane disability help hurt|إصابة إعاقة ضرر عصا
🩺|stethoscope|doctor heart medicine|أداة دكتور طب طبيب
🩻|x-ray|bones doctor medical skeleton skull|طبي طبيب عظام
🚪|door|back closet front
🛗|elevator|accessibility hoist lift
🪞|mirror|makeup reflection reflector speculum
🪟|window|air frame fresh opening transparent
🛏️|bed|hotel sleep
🛋️|couch and lamp|hotel
🪑|chair|seat sit
🚽|toilet|bathroom
🪠|plunger|cup force plumber poop suction
🚿|shower|water
🛁|bathtub
🪤|mouse trap|bait cheese lure mousetrap snare
🪒|razor|sharp shave
🧴|lotion bottle|moisturizer shampoo sunscreen
🧷|safety pin|diaper punk rock
🧹|broom|cleaning sweeping witch
🧺|basket|farming laundry picnic
🧻|roll of paper|toilet towels|بكرة كلينكس مناديل
🪣|bucket|cask pail vat|أدوات أشياء برميل تنظيف
🧼|soap|bar bathing clean cleaning lather|استحمام اغتسال تنظيف تنظيفة
🫧|bubbles|burp clean floating pearl soap|تنظيف جشاء صابون طفو
🪥|toothbrush|bathroom clean dental hygiene teeth|أداة أسنان أشياء تسوس
🧽|sponge|absorbing cleaning porous soak|إسفنج إسفنجة اسفنجة تنظيف
🧯|fire extinguisher|quench|إخماد إطفاء حريق
🛒|shopping cart|trolley
🚬|cigarette|smoking
⚰️|coffin|dead death vampire|تابوت دفن موت
🪦|headstone|cemetery dead grave graveyard memorial|أشياء أماكن شاهد عزاء
⚱️|funeral urn|ashes death|جنازة رماد وفاة
🧿|nazar amulet|bead blue charm evil-eye talisman|أزرق تعويذة تميمة حاسد
🪬|hamsa|amulet Fatima fortune guide hand
🗿|moai|face moyai statue stoneface travel|أصنام تمثال سفر صنم
🪧|placard|demonstration notice picket plaque protest|أشياء إعلان اعتصام تعليمات
🪪|identification card|credentials document license security|أمان رخصة`],
  ["Symbols", `🏧|ATM sign|automated bank cash money teller|ATM بنك فلوس كاش
🚮|litter in bin sign|litterbin|إشارة اشارة رمز
🚰|potable water|drinking|حنفية شرب عطش
♿|wheelchair symbol|access handicap|إشارة دخول رمز
🚹|men’s room|bathroom lavatory man restroom toilet|إشارة تواليت للرجال مرحاض
🚺|women’s room|bathroom lavatory restroom toilet WC|wc إشارة حمام رمز
🚻|restroom|bathroom lavatory toilet WC|wc حمام خلاء رمز
🚼|baby symbol|changing|رمز طفل ولد
🚾|water closet|bathroom lavatory restroom toilet WC|WC حمام خزانة خلاء
🛂|passport control||باسبور رمز سفر مراقبة
🛃|customs|packing|جمارك جمرك رمز
🛄|baggage claim|arrived bags case checked journey|حقائب شناط
🛅|left luggage|baggage case locker|أمتعة امتعة تخزين خزانة
⚠️|warning|caution|إشارة اشارة تحذير تنبيه
🚸|children crossing|pedestrian traffic|أطفال إشارة رمز عبور
⛔|no entry|do fail forbidden not pass|بتاتا رمز كلا ممنوع
🚫|prohibited|entry forbidden no not smoke|إشارة رمز كلا ممنوع
🚳|no bicycles|bike forbidden not prohibited|بسكلات دراجة رمز مركبة
🚭|no smoking|forbidden not prohibited smoke|إشارة اشارة رمز
🚯|no littering|forbidden not prohibited|إشارة رمز نظافة
🚱|non-potable water|dry non-drinking prohibited|جفاف مياه
🚷|no pedestrians|forbidden not prohibited|إشارة رمز مشاة
📵|no mobile phones|cell forbidden not prohibited telephone|جوال خلوي رمز نقال
🔞|no one under eighteen|18 age forbidden not prohibited|18 رمز قاصر
☢️|radioactive|sign|إشارة إشعاع اشارة اشعة
☣️|biohazard|sign|إشارة اشارة رمز
⬆️|up arrow|cardinal direction north|اتجاه رمز سهم شمال
↗️|up-right arrow|direction intercardinal northeast|اتجاه رمز سهم
➡️|right arrow|cardinal direction east|اتجاه رمز سهم شرق
↘️|down-right arrow|direction intercardinal southeast|اتجاه رمز سهم
⬇️|down arrow|cardinal direction south|اتجاه جنوب رمز سهم
↙️|down-left arrow|direction intercardinal southwest|اتجاه رمز سهم كاردينال
⬅️|left arrow|cardinal direction west|اتجاه سهم غرب كاردينال
↖️|up-left arrow|direction intercardinal northwest|اتجاه رمز سهم كاردينال
↕️|up-down arrow||رمز سهم
↔️|left-right arrow||رمز سهم
↩️|right arrow curving left||رمز سهم
↪️|left arrow curving right||رمز سهم
⤴️|right arrow curving up||رمز سهم
⤵️|right arrow curving down||رمز سهم لأسفل
🔃|clockwise vertical arrows|refresh reload|رمز
🔄|counterclockwise arrows button|again anticlockwise deja refresh rewindershins|أسهم رمز سهم مجددا
🔙|BACK arrow||رجوع سهم
🔚|END arrow||النهاية انتهاء ايسر رمز
🔛|ON! arrow|mark|تعجب رمز سهم
🔜|SOON arrow|brb omw|راجع سهم عودة قريباً
🔝|TOP arrow|homie up|أعلى اعلى توب رمز
🛐|place of worship|pray religion|دين رمز صلاة عبادة
⚛️|atom symbol|atheist
🕉️|om|Hindu religion|دين رمز هندوسي
✡️|star of David|Jew Jewish judaism religion
☸️|wheel of dharma|Buddhist religion|بوذي دارما دين رمز
☯️|yin yang|difficult lives religion tao taoist|تكامل دين رمز صعب
✝️|latin cross|christ Christian religion
☦️|orthodox cross|Christian religion
☪️|star and crescent|islam Muslim ramadan religion|إسلام دين رمز مسلم
☮️|peace symbol|healing peaceful|رمز سلام شفاء
🕎|menorah|candelabrum candlestick hanukkah jewish judaism
🔯|dotted six-pointed star|fortune jewish judaism
🪯|khanda|Deg Fateh Khalsa religion Sikh
♈|Aries|horoscope ram zodiac|أبراج الأبراج الحمل برج
♉|Taurus|bull horoscope ox zodiac|أبراج الأبراج الثور برج
♊|Gemini|horoscope twins zodiac|أبراج الأبراج الجوزاء برج
♋|Cancer|crab horoscope zodiac|أبراج الأبراج السرطان برج
♌|Leo|horoscope lion zodiac|أبراج الأبراج الأسد برج
♍|Virgo|horoscope zodiac|أبراج الأبراج العذراء برج
♎|Libra|balance horoscope justice scales zodiac|أبراج الأبراج الميزان برج
♏|Scorpio|horoscope scorpion Scorpius zodiac|أبراج الأبراج العقرب برج
♐|Sagittarius|archer horoscope zodiac|أبراج الأبراج القوس برج
♑|Capricorn|goat horoscope zodiac|أبراج الأبراج الجدي برج
♒|Aquarius|bearer horoscope water zodiac|أبراج الأبراج الدلو برج
♓|Pisces|fish horoscope zodiac|أبراج الأبراج الحوت برج
⛎|Ophiuchus|bearer serpent snake zodiac|الأبراج الحواء برج رمز
🔀|shuffle tracks button|arrow crossed|أسهم خلط
🔁|repeat button|arrow clockwise|أسهم تكرار
🔂|repeat single button|arrow clockwise once|رمز سهم
▶️|play button|arrow right triangle|تشغيل زر سهم مثلث
⏩|fast-forward button|arrow double|رمز زر سهم يمين
⏭️|next track button|arrow scene triangle|التالي رمز زر سهم
⏯️|play or pause button|arrow right triangle|تشغيل رمز زر سهم
◀️|reverse button|arrow left triangle|ترجيع زر سهم مثلث
⏪|fast reverse button|arrow double rewind|رمز زر سهم يسار
⏮️|last track button|arrow previous scene triangle|رمز زر سهم مثلث
🔼|upwards button|arrow red|زر لأعلى مثلث
⏫|fast up button|arrow double|أعلى رمز زر سهم
🔽|downwards button|arrow red|رمز زر لأسفل مثلث
⏬|fast down button|arrow double|أسفل رمز زر سهم
⏸️|pause button|bar double vertical|شريط ضعف متوازٍ وقف
⏹️|stop button|square|إيقاف زر مربع
⏺️|record button|circle|تسجيل دائرة زر
⏏️|eject button||خروج
🎦|cinema|camera film movie|ترفيه سينما فيلم كاميرا
🔅|dim button|brightness low|رمز زر سطوع معتم
🔆|bright button|brightness light|حرارة رمز زر ساطع
📶|antenna bars|cell communication mobile phone signal|أنتين إشارة الإشارة تواصل
🛜|wireless|broadband computer connectivity hotspot internet|wlan إنترنت شبكة كمبيوتر
📳|vibration mode|cell communication mobile phone telephone|تليفون جوال رمز هاتف
📴|mobile phone off|cell telephone|تليفون جوال رمز
♀️|female sign|woman|مؤنث
♂️|male sign|man|مذكر
⚧️|transgender symbol
✖️|multiply|× cancel multiplication sign x|× x إلغاء خطا
➕|plus|+|+ بلس جمع رمز
➖|minus|- − heavy math sign|− رمز رياضيات طرح
➗|divide|÷ division heavy math sign|÷ تقسيم رمز رياضيات
🟰|heavy equals sign|answer equality math|إجابة رياضيات يساوي
♾️|infinity|forever unbounded universal
‼️|double exclamation mark|! !! bangbang punctuation|تعجب رمز علامة مدهش
⁉️|exclamation question mark|! !? ? interrobang punctuation|استفهام التعجب ترقيم رمز
❓|red question mark|? punctuation|استفهام ترقيم رمز سؤال
❔|white question mark|? outlined punctuation|استفهام ترقيم رمز
❕|white exclamation mark|! outlined punctuation|ترقيم تعجب رمز
❗|red exclamation mark|! punctuation|ترقيم تعجب رمز علامة
〰️|wavy dash|punctuation|رمز شرطة علامة مموج
💱|currency exchange|bank money|أموال بنك عملة فلوس
💲|heavy dollar sign|billion cash charge currency million|أموال ثروة دفع دولار
⚕️|medical symbol|aesculapius medicine staff|رمز صيدلية طب فريق
♻️|recycling symbol|recycle|إشارة تدوير صلبة
⚜️|fleur-de-lis|knights|رمز زنبقة زهرة فارس
🔱|trident emblem|anchor poseidon ship tool|اداة رمز سفينة شعار
📛|name badge||اسم رمز ملصق
🔰|Japanese symbol for beginner|chevron green leaf tool yellow|شوفرون مبتدئ ورقة ياباني
⭕|hollow red circle|heavy large|o دائرة
✅|check mark button|✓ checked checkmark complete completed|تحديد تم صح
☑️|check box with check|✓ ballot checked done off|اختيار اقتراع رمز صح
✔️|check mark|✓ checked checkmark done heavy|تحديد تم رمز علامة
❌|cross mark|× cancel multiplication multiply x|x إلغاء اكس رمز
❎|cross mark button|× multiplication multiply square x|رمز ضرب علامة مربع
➰|curly loop||أنشوطة رمز عقدة
➿|double curly loop||اليابان رمز عقدة
〽️|part alternation mark||بديل جزء رمز علامة
✳️|eight-spoked asterisk|*|* رمز نجمة
✴️|eight-pointed star|*|* رمز نجمة
❇️|sparkle|*|رمز شرارة لامع ومضة
©️|copyright||رمز
®️|registered||رمز مسجل مسجَّل
™️|trade mark|TM trademark|إشارة رمز
🫟|splatter|drip holi ink liquid mess|انسكاب بخ بقع بقعة
#️⃣|keycap: #
*️⃣|keycap: *
0️⃣|keycap: 0
1️⃣|keycap: 1
2️⃣|keycap: 2
3️⃣|keycap: 3
4️⃣|keycap: 4
5️⃣|keycap: 5
6️⃣|keycap: 6
7️⃣|keycap: 7
8️⃣|keycap: 8
9️⃣|keycap: 9
🔟|keycap: 10
🔠|input latin uppercase|ABCD letters|رمز زر
🔡|input latin lowercase|abcd letters
🔢|input numbers|1234|١٢٣٤ أرقام أعداد ارقام
🔣|input symbols|&amp; % ♪ 〒|&amp;٪ ادخال رمز رموز
🔤|input latin letters|abc alphabet|ABC إنجليزي ادخال رمز
🅰️|A button (blood type)||إيه رمز فصيلة
🆎|AB button (blood type)||رمز فصيلة
🅱️|B button (blood type)||بي دم فصيلة
🆑|CL button||زر مسح
🆒|COOL button||بارد حلو رائع لطيف
🆓|FREE button||free حر زر مجاني
ℹ️|information||رمز معلومات
🆔|ID button|identity|id رمز هوية
Ⓜ️|circled M||إم دائرة
🆕|NEW button||new جديد رمز زر
🆖|NG button||ng رمز
🅾️|O button (blood type)||رمز
🆗|OK button|okay|ok اوكي رمز موافق
🅿️|P button|parking|انتظار رمز زر كاراج
🆘|SOS button|help|sos أنقذوني إسعاف النجدة
🆙|UP! button|mark|أعلى رمز علامة فوق
🆚|VS button|versus|زر ضد مقابل
🈁|Japanese “here” button|katakana|رمز ياباني
🈂️|Japanese “service charge” button|katakana|مجاناً مجاني ياباني
🈷️|Japanese “monthly amount” button|ideograph|اليابانية رمز زر ياباني
🈶|Japanese “not free of charge” button|ideograph|رمز زر يابان ياباني
🈯|Japanese “reserved” button|ideograph|الياباني رمز
🉐|Japanese “bargain” button|ideograph|اليابان رمز
🈹|Japanese “discount” button|ideograph|باليابانية رمز
🈚|Japanese “free of charge” button|ideograph|الياباني مجاني ياباتي
🈲|Japanese “prohibited” button|ideograph|رمز ياباني
🉑|Japanese “acceptable” button|ideograph|صينية ياباني
🈸|Japanese “application” button|ideograph|رمز زر صيني ياباني
🈴|Japanese “passing grade” button|ideograph|الصينية رمز ياباني
🈳|Japanese “vacancy” button|ideograph|رمز صيني ياباني
㊗️|Japanese “congratulations” button|ideograph|تهانينا صينية مبروك
㊙️|Japanese “secret” button|ideograph|سر صيني
🈺|Japanese “open for business” button|ideograph|رمز صيني ياباني
🈵|Japanese “no vacancy” button|ideograph|الصينية رمز زر ياباني
🔴|red circle|geometric|أحمر دائرة
🟠|orange circle||أشكال برتقالي دائرة شكل
🟡|yellow circle||أشكال أصفر إشارة دائرة
🟢|green circle||أخضر أشكال إشارة دائرة
🔵|blue circle|geometric|أزرق دائرة
🟣|purple circle||أرجواني أشكال بنفسجي دائرة
🟤|brown circle||أشكال بني دائرة شكل
⚫|black circle|geometric|دائرة هندسية
⚪|white circle|geometric|دائرة هندسي
🟥|red square|card penalty|أحمر أشكال بطاقة شكل
🟧|orange square||أشكال أورونج برتقالي بطاقة
🟨|yellow square|card penalty|أشكال أصفر إنذار بطاقة
🟩|green square||أخضر أشكال بطاقة شكل
🟦|blue square||أزرق أشكال بطاقة شكل
🟪|purple square||أشكال بنفسجي شكل مربع
🟫|brown square||أشكال بني شكل مربع
⬛|black large square|geometric|مربع هندسي
⬜|white large square|geometric|مربع هندسي
◼️|black medium square|geometric|مربع هندسي
◻️|white medium square|geometric|مربع هندسي
◾|black medium-small square|geometric|مربع هندسي
◽|white medium-small square|geometric|مربع هندسي
▪️|black small square|geometric|مربع هندسي
▫️|white small square|geometric|مربع هندسة
🔶|large orange diamond|geometric|برتقالي ماسة مُعني
🔷|large blue diamond|geometric|أزرق رمز ماسة معين
🔸|small orange diamond|geometric|برتقالي رباعي ماسة مُعيـن
🔹|small blue diamond|geometric|أزرق الماسة رمز ماسة
🔺|red triangle pointed up|geometric|أحمر مثلث
🔻|red triangle pointed down|geometric|أحمر رمز مثلث
💠|diamond with a dot|comic geometric|جذاب ماسة مشاعر مُعين
🔘|radio button|geometric|تبادلي راديو زر
🔳|white square button|geometric outlined|زر مربع
🔲|black square button|geometric|زر مربع`],
  ["Flags", `🏁|chequered flag|checkered finish flags game race
🚩|triangular flag|construction golf post
🎌|crossed flags|celebration Japanese
🏴|black flag|waving
🏳️|white flag|waving
🏳️‍🌈|rainbow flag|bisexual gay genderqueer glbt glbtq
🏳️‍⚧️|transgender flag|blue light pink white
🏴‍☠️|pirate flag|Jolly plunder Roger treasure
🇦🇨|Ascension Island
🇦🇩|Andorra
🇦🇪|United Arab Emirates
🇦🇫|Afghanistan
🇦🇬|Antigua & Barbuda
🇦🇮|Anguilla
🇦🇱|Albania
🇦🇲|Armenia
🇦🇴|Angola
🇦🇶|Antarctica
🇦🇷|Argentina
🇦🇸|American Samoa
🇦🇹|Austria
🇦🇺|Australia
🇦🇼|Aruba
🇦🇽|Åland Islands
🇦🇿|Azerbaijan
🇧🇦|Bosnia & Herzegovina
🇧🇧|Barbados
🇧🇩|Bangladesh
🇧🇪|Belgium
🇧🇫|Burkina Faso
🇧🇬|Bulgaria
🇧🇭|Bahrain
🇧🇮|Burundi
🇧🇯|Benin
🇧🇱|St. Barthélemy
🇧🇲|Bermuda
🇧🇳|Brunei
🇧🇴|Bolivia
🇧🇶|Caribbean Netherlands
🇧🇷|Brazil
🇧🇸|Bahamas
🇧🇹|Bhutan
🇧🇻|Bouvet Island
🇧🇼|Botswana
🇧🇾|Belarus
🇧🇿|Belize
🇨🇦|Canada
🇨🇨|Cocos (Keeling) Islands
🇨🇩|Congo - Kinshasa
🇨🇫|Central African Republic
🇨🇬|Congo - Brazzaville
🇨🇭|Switzerland
🇨🇮|Côte d’Ivoire
🇨🇰|Cook Islands
🇨🇱|Chile
🇨🇲|Cameroon
🇨🇳|China
🇨🇴|Colombia
🇨🇵|Clipperton Island
🇨🇶|Sark
🇨🇷|Costa Rica
🇨🇺|Cuba
🇨🇻|Cape Verde
🇨🇼|Curaçao
🇨🇽|Christmas Island
🇨🇾|Cyprus
🇨🇿|Czechia
🇩🇪|Germany
🇩🇬|Diego Garcia
🇩🇯|Djibouti
🇩🇰|Denmark
🇩🇲|Dominica
🇩🇴|Dominican Republic
🇩🇿|Algeria
🇪🇦|Ceuta & Melilla
🇪🇨|Ecuador
🇪🇪|Estonia
🇪🇬|Egypt
🇪🇭|Western Sahara
🇪🇷|Eritrea
🇪🇸|Spain
🇪🇹|Ethiopia
🇪🇺|European Union
🇫🇮|Finland
🇫🇯|Fiji
🇫🇰|Falkland Islands
🇫🇲|Micronesia
🇫🇴|Faroe Islands
🇫🇷|France
🇬🇦|Gabon
🇬🇧|United Kingdom
🇬🇩|Grenada
🇬🇪|Georgia
🇬🇫|French Guiana
🇬🇬|Guernsey
🇬🇭|Ghana
🇬🇮|Gibraltar
🇬🇱|Greenland
🇬🇲|Gambia
🇬🇳|Guinea
🇬🇵|Guadeloupe
🇬🇶|Equatorial Guinea
🇬🇷|Greece
🇬🇸|South Georgia & South Sandwich Islands
🇬🇹|Guatemala
🇬🇺|Guam
🇬🇼|Guinea-Bissau
🇬🇾|Guyana
🇭🇰|Hong Kong SAR China
🇭🇲|Heard & McDonald Islands
🇭🇳|Honduras
🇭🇷|Croatia
🇭🇹|Haiti
🇭🇺|Hungary
🇮🇨|Canary Islands
🇮🇩|Indonesia
🇮🇪|Ireland
🇮🇱|Israel
🇮🇲|Isle of Man
🇮🇳|India
🇮🇴|British Indian Ocean Territory
🇮🇶|Iraq
🇮🇷|Iran
🇮🇸|Iceland
🇮🇹|Italy
🇯🇪|Jersey
🇯🇲|Jamaica
🇯🇴|Jordan
🇯🇵|Japan
🇰🇪|Kenya
🇰🇬|Kyrgyzstan
🇰🇭|Cambodia
🇰🇮|Kiribati
🇰🇲|Comoros
🇰🇳|St. Kitts & Nevis
🇰🇵|North Korea
🇰🇷|South Korea
🇰🇼|Kuwait
🇰🇾|Cayman Islands
🇰🇿|Kazakhstan
🇱🇦|Laos
🇱🇧|Lebanon
🇱🇨|St. Lucia
🇱🇮|Liechtenstein
🇱🇰|Sri Lanka
🇱🇷|Liberia
🇱🇸|Lesotho
🇱🇹|Lithuania
🇱🇺|Luxembourg
🇱🇻|Latvia
🇱🇾|Libya
🇲🇦|Morocco
🇲🇨|Monaco
🇲🇩|Moldova
🇲🇪|Montenegro
🇲🇫|St. Martin
🇲🇬|Madagascar
🇲🇭|Marshall Islands
🇲🇰|North Macedonia
🇲🇱|Mali
🇲🇲|Myanmar (Burma)
🇲🇳|Mongolia
🇲🇴|Macao SAR China
🇲🇵|Northern Mariana Islands
🇲🇶|Martinique
🇲🇷|Mauritania
🇲🇸|Montserrat
🇲🇹|Malta
🇲🇺|Mauritius
🇲🇻|Maldives
🇲🇼|Malawi
🇲🇽|Mexico
🇲🇾|Malaysia
🇲🇿|Mozambique
🇳🇦|Namibia
🇳🇨|New Caledonia
🇳🇪|Niger
🇳🇫|Norfolk Island
🇳🇬|Nigeria
🇳🇮|Nicaragua
🇳🇱|Netherlands
🇳🇴|Norway
🇳🇵|Nepal
🇳🇷|Nauru
🇳🇺|Niue
🇳🇿|New Zealand
🇴🇲|Oman
🇵🇦|Panama
🇵🇪|Peru
🇵🇫|French Polynesia
🇵🇬|Papua New Guinea
🇵🇭|Philippines
🇵🇰|Pakistan
🇵🇱|Poland
🇵🇲|St. Pierre & Miquelon
🇵🇳|Pitcairn Islands
🇵🇷|Puerto Rico
🇵🇸|Palestinian Territories
🇵🇹|Portugal
🇵🇼|Palau
🇵🇾|Paraguay
🇶🇦|Qatar
🇷🇪|Réunion
🇷🇴|Romania
🇷🇸|Serbia
🇷🇺|Russia
🇷🇼|Rwanda
🇸🇦|Saudi Arabia
🇸🇧|Solomon Islands
🇸🇨|Seychelles
🇸🇩|Sudan
🇸🇪|Sweden
🇸🇬|Singapore
🇸🇭|St. Helena
🇸🇮|Slovenia
🇸🇯|Svalbard & Jan Mayen
🇸🇰|Slovakia
🇸🇱|Sierra Leone
🇸🇲|San Marino
🇸🇳|Senegal
🇸🇴|Somalia
🇸🇷|Suriname
🇸🇸|South Sudan
🇸🇹|São Tomé & Príncipe
🇸🇻|El Salvador
🇸🇽|Sint Maarten
🇸🇾|Syria
🇸🇿|Eswatini
🇹🇦|Tristan da Cunha
🇹🇨|Turks & Caicos Islands
🇹🇩|Chad
🇹🇫|French Southern Territories
🇹🇬|Togo
🇹🇭|Thailand
🇹🇯|Tajikistan
🇹🇰|Tokelau
🇹🇱|Timor-Leste
🇹🇲|Turkmenistan
🇹🇳|Tunisia
🇹🇴|Tonga
🇹🇷|Türkiye
🇹🇹|Trinidad & Tobago
🇹🇻|Tuvalu
🇹🇼|Taiwan
🇹🇿|Tanzania
🇺🇦|Ukraine
🇺🇬|Uganda
🇺🇲|U.S. Outlying Islands
🇺🇳|United Nations
🇺🇸|United States
🇺🇾|Uruguay
🇺🇿|Uzbekistan
🇻🇦|Vatican City
🇻🇨|St. Vincent & Grenadines
🇻🇪|Venezuela
🇻🇬|British Virgin Islands
🇻🇮|U.S. Virgin Islands
🇻🇳|Vietnam
🇻🇺|Vanuatu
🇼🇫|Wallis & Futuna
🇼🇸|Samoa
🇽🇰|Kosovo
🇾🇪|Yemen
🇾🇹|Mayotte
🇿🇦|South Africa
🇿🇲|Zambia
🇿🇼|Zimbabwe
🏴󠁧󠁢󠁥󠁮󠁧󠁿|England
🏴󠁧󠁢󠁳󠁣󠁴󠁿|Scotland
🏴󠁧󠁢󠁷󠁬󠁳󠁿|Wales`],
];
