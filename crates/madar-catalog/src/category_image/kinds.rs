//! The catalogue: every kind of menu category that has a built-in picture.
//!
//! One entry per kind: its key (stable: it is stored on a category a shop
//! pinned to it, and it names the art file), the name the dashboards show in
//! English and Arabic, the terms a category's name is matched against, and
//! the picture (`art/category/<key>.svg`, read in at compile time, so a kind
//! without its file does not build).
//!
//! **Adding a kind:** add an entry here, draw `art/category/<key>.svg` to the
//! set's rules (see `art/category/README.md`), add cases to
//! `vectors/category_image_vectors.json`, and raise [`CATALOG_VERSION`]. The
//! tests refuse a term two kinds share, a file with no kind and art off the
//! set's rules. Never rename or reuse a key: retire the entry instead.
//!
//! **Terms.** Written as a shop would write them, in either language and in
//! the common Egyptian spellings; they are folded by the same steps as the
//! names (`normalize`), so one spelling covers its case, article, hamza and
//! plural forms. A term is matched as whole words, never inside a word. Its
//! rank says how much it tells:
//!
//! - [`DISH`]: a named dish or drink (`pizza`, `latte`, `شاورما`).
//! - [`FORMAT`]: a way of serving that holds other things (`sandwich`).
//! - [`TRAIT`]: an ingredient, a flavour or an occasion (`chicken`, `sweet`,
//!   `breakfast`): it describes a dish named beside it.
//! - [`GENERIC`]: a word for a whole section (`drinks`, `meals`, `hot`): it
//!   only answers when the rest of the name is understood too.

/// Raised whenever a kind, a term, a rank or a picture changes.
pub const CATALOG_VERSION: u32 = 1;

/// A named dish or drink.
pub const DISH: u8 = 4;
/// A way of serving that holds other things.
pub const FORMAT: u8 = 3;
/// An ingredient, a flavour or an occasion.
pub const TRAIT: u8 = 2;
/// A word for a whole section.
pub const GENERIC: u8 = 1;

/// One term of a kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Term {
    pub text: &'static str,
    /// [`DISH`], [`FORMAT`], [`TRAIT`] or [`GENERIC`].
    pub rank: u8,
}

/// One kind of menu category and its picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kind {
    /// Stable, `snake_case`. Stored on a category pinned to this kind.
    pub key: &'static str,
    pub name_en: &'static str,
    pub name_ar: &'static str,
    pub terms: &'static [Term],
    /// The picture, as SVG text.
    pub art: &'static str,
}

macro_rules! kinds {
    ($(
        $key:ident {
            en: $en:literal,
            ar: $ar:literal,
            $( $rank:ident: [ $( $term:literal ),+ $(,)? ] ),+ $(,)?
        }
    )+) => {
        /// Every kind, in the order the dashboards list them.
        pub const KINDS: &[Kind] = &[
            $( Kind {
                key: stringify!($key),
                name_en: $en,
                name_ar: $ar,
                terms: &[ $( $( Term { text: $term, rank: $rank } ),+ ),+ ],
                art: include_str!(concat!("../../art/category/", stringify!($key), ".svg")),
            } ),+
        ];
    };
}

kinds! {
    // ── Drinks ──────────────────────────────────────────────────────────
    coffee {
        en: "Coffee",
        ar: "قهوة",
        DISH: [
            "coffee", "kahwa", "ahwa", "espresso", "latte", "cappuccino", "americano",
            "flat white", "cortado", "macchiato", "mocha", "piccolo", "ristretto", "doppio",
            "turkish coffee", "arabic coffee", "french coffee", "filter coffee", "drip coffee",
            "pour over", "v60", "chemex", "spanish latte", "brew", "nescafe",
            "قهوة", "كوفي", "اسبريسو", "اسبرسو", "اكسبريسو", "لاتيه", "لاتي", "كابتشينو",
            "كابوتشينو", "كاباتشينو", "امريكانو", "فلات وايت", "كورتادو", "ماكياتو", "مكياتو",
            "موكا", "قهوة تركي", "قهوة تركية", "قهوة فرنساوي", "قهوة فرنسية", "قهوة عربي",
            "قهوة عربية", "قهوة سادة", "سبانش لاتيه", "نسكافيه",
        ],
    }
    hot_drinks {
        en: "Hot drinks",
        ar: "مشروبات ساخنة",
        DISH: [
            "hot drink", "hot beverage", "hot coffee", "warm drink", "sahlab",
            "مشروبات ساخنة", "مشروب ساخن", "مشروبات سخنة", "مشروب سخن", "قهوة ساخنة",
            "هوت درينكس", "سحلب", "حمص الشام",
        ],
        GENERIC: ["hot", "ساخن", "ساخنة", "سخن", "سخنة"],
    }
    iced_coffee {
        en: "Iced coffee",
        ar: "قهوة مثلجة",
        DISH: [
            "iced coffee", "ice coffee", "cold coffee", "cold brew", "iced latte",
            "iced americano", "iced mocha", "iced cappuccino", "iced espresso",
            "iced spanish latte", "iced flat white",
            "ايس كوفي", "ايسكوفي", "قهوة مثلجة", "قهوة باردة", "قهوة ساقعة", "ايس لاتيه",
            "ايس امريكانو", "ايس موكا", "ايس كابتشينو", "كولد برو",
        ],
    }
    cold_drinks {
        en: "Cold drinks",
        ar: "مشروبات باردة",
        DISH: [
            "cold drink", "cold beverage", "iced drink", "iced beverage", "ice drink",
            "مشروبات باردة", "مشروب بارد", "مشروبات مثلجة", "مشروبات ساقعة", "كولد درينكس",
        ],
        GENERIC: ["cold", "iced", "بارد", "باردة", "ساقع", "ساقعة", "مثلج", "مثلجة"],
    }
    frappe {
        en: "Frappé",
        ar: "فرابيه",
        DISH: [
            "frappe", "frappuccino", "frap", "blended", "blended coffee", "blended drink",
            "ice blended",
            "فرابيه", "فرابتشينو", "فرابوتشينو", "فراب", "بلندد",
        ],
    }
    tea {
        en: "Tea",
        ar: "شاي",
        DISH: [
            "tea", "chai", "chai latte", "karak", "karak tea", "hot tea", "green tea",
            "black tea", "mint tea", "milk tea",
            "شاي", "شاي اخضر", "شاي كرك", "كرك", "شاي بلبن", "شاي بالنعناع", "شاي ساخن",
        ],
    }
    iced_tea {
        en: "Iced tea",
        ar: "شاي مثلج",
        DISH: [
            "iced tea", "ice tea", "cold tea",
            "شاي مثلج", "شاي بارد", "ايس تي",
        ],
    }
    matcha {
        en: "Matcha",
        ar: "ماتشا",
        DISH: [
            "matcha", "matcha latte", "iced matcha latte",
            "ماتشا", "ماتشا لاتيه", "ايس ماتشا لاتيه",
        ],
    }
    hot_chocolate {
        en: "Hot chocolate",
        ar: "شوكولاتة ساخنة",
        DISH: [
            "hot chocolate", "hot cocoa", "cocoa",
            "شوكولاتة ساخنة", "شوكولا ساخنة", "هوت شوكليت", "هوت شوكلت",
            "هوت شوكولت", "هوت تشوكلت", "كاكاو",
        ],
    }
    juices {
        en: "Juices",
        ar: "عصائر",
        DISH: [
            "juice", "lemonade",
            "عصير", "عصائر", "عصيرات", "ليمونادة", "ليموناضة", "جوس",
        ],
    }
    smoothies {
        en: "Smoothies",
        ar: "سموذي",
        DISH: ["smoothie", "سموذي", "سموزي", "سموثي", "سمووذي"],
    }
    milkshakes {
        en: "Milkshakes",
        ar: "ميلك شيك",
        DISH: [
            "milkshake", "milk shake", "shake",
            "ميلك شيك", "ميلكشيك", "ملك شيك", "ميلك شيكس", "شيك",
        ],
    }
    mocktails {
        en: "Mojitos & mocktails",
        ar: "موهيتو وموكتيل",
        DISH: [
            "mojito", "mocktail", "cocktail", "refresher",
            "موهيتو", "موخيتو", "مهيتو", "موكتيل", "موكتيلات", "كوكتيل", "كوكتيلات", "ريفريشر",
        ],
    }
    soft_drinks {
        en: "Soft drinks",
        ar: "مشروبات غازية",
        DISH: [
            "soft drink", "soda", "fizzy drink", "carbonated drink", "canned drink", "can",
            "cola", "pepsi", "coca cola", "coke", "sprite", "fanta", "7up", "mirinda",
            "schweppes",
            "مشروبات غازية", "مشروب غازي", "غازيات", "كانز", "كانزات", "حاجة ساقعة", "صودا",
            "كولا", "بيبسي", "كوكاكولا", "كوكا كولا", "سبرايت", "فانتا", "سفن اب", "ميرندا",
            "شويبس",
        ],
    }
    water {
        en: "Water",
        ar: "مياه",
        DISH: [
            "water", "mineral water", "still water", "bottled water", "sparkling water",
            "مياه", "مياه معدنية", "مياه غازية", "ميه", "ميه معدنية",
        ],
    }
    energy_drinks {
        en: "Energy drinks",
        ar: "مشروبات الطاقة",
        DISH: [
            "energy drink", "red bull", "redbull",
            "مشروبات الطاقة", "مشروب طاقة", "ريد بول", "ريدبول", "انرجي درينك",
        ],
        GENERIC: ["energy", "طاقة", "انرجي"],
    }
    yogurt {
        en: "Yogurt",
        ar: "زبادي",
        DISH: [
            "yogurt", "yoghurt", "yoghourt", "zabadi",
            "زبادي", "زبادي خلاط", "رايب", "لبن رايب",
        ],
    }
    herbal {
        en: "Herbal drinks",
        ar: "أعشاب",
        DISH: [
            "herbal", "herb", "herbal tea", "herbal drink", "infusion", "anise", "hibiscus",
            "karkade", "chamomile",
            "اعشاب", "شاي اعشاب", "ينسون", "كركديه", "قرفة", "بابونج", "زنجبيل", "حلبة", "تليو",
        ],
    }
    drinks {
        en: "Drinks",
        ar: "مشروبات",
        GENERIC: ["drink", "beverage", "مشروب", "مشروبات", "درينك", "درينكس"],
    }

    // ── Bakery and sweets ───────────────────────────────────────────────
    bakery {
        en: "Bakery",
        ar: "مخبوزات",
        DISH: [
            "bakery", "baked goods", "baked", "pastry", "bread", "danish", "muffin",
            "cinnamon roll",
            "مخبوزات", "معجنات", "مخبز", "خبز", "عيش", "باتيه", "بيكري", "دانش", "مافن",
            "سينابون", "سينامون رول",
        ],
    }
    croissants {
        en: "Croissants",
        ar: "كرواسون",
        DISH: ["croissant", "كرواسون", "كرواسان", "كروسون", "كروسان"],
    }
    desserts {
        en: "Desserts",
        ar: "حلويات",
        DISH: ["dessert", "حلويات", "حلوى", "ديزرت", "ديسرت", "تحلية", "سويتس"],
        TRAIT: ["sweet", "حلو", "حلا", "سويت"],
    }
    cakes {
        en: "Cakes",
        ar: "كيك",
        DISH: [
            "cake", "cheesecake", "cheese cake", "cupcake", "cup cake", "gateau", "gateaux",
            "torte", "tart",
            "كيك", "كيكة", "كيكات", "تورتة", "تورت", "جاتوه", "جاتو", "تشيز كيك", "تشيزكيك",
            "كب كيك", "كاب كيك", "تارت",
        ],
    }
    cookies {
        en: "Cookies & brownies",
        ar: "كوكيز وبراونيز",
        DISH: [
            "cookie", "biscuit", "brownie",
            "كوكيز", "كوكي", "بسكويت", "بسكوت", "براونيز", "براوني",
        ],
    }
    donuts {
        en: "Donuts",
        ar: "دوناتس",
        DISH: ["donut", "doughnut", "دوناتس", "دونات", "دونتس", "دونت"],
    }
    waffles {
        en: "Waffles",
        ar: "وافل",
        DISH: ["waffle", "وافل", "وافلز"],
    }
    pancakes {
        en: "Pancakes",
        ar: "بان كيك",
        DISH: ["pancake", "pan cake", "بان كيك", "بانكيك", "بان كيكس"],
    }
    crepes {
        en: "Crêpes",
        ar: "كريب",
        DISH: ["crepe", "كريب", "كريبات"],
    }
    ice_cream {
        en: "Ice cream",
        ar: "آيس كريم",
        DISH: [
            "ice cream", "icecream", "gelato", "sundae", "soft serve", "sorbet",
            "ايس كريم", "ايسكريم", "جيلاتي", "جيلاتو", "بوظة", "مثلجات",
        ],
    }
    oriental_sweets {
        en: "Oriental sweets",
        ar: "حلويات شرقية",
        DISH: [
            "oriental sweet", "oriental dessert", "eastern sweet", "arabic sweet", "kunafa",
            "konafa", "knafeh", "basbousa", "baklava",
            "حلويات شرقية", "حلو شرقي", "كنافة", "بسبوسة", "بقلاوة", "قطايف", "ام علي",
            "ارز بلبن", "رز بلبن", "مهلبية",
        ],
    }

    // ── Food ────────────────────────────────────────────────────────────
    breakfast {
        en: "Breakfast",
        ar: "فطار",
        DISH: ["omelette", "omelet", "egg", "french toast", "بيض", "اومليت", "فرنش توست"],
        TRAIT: ["breakfast", "brunch", "فطار", "فطور", "افطار", "بريكفاست", "برانش"],
    }
    sandwiches {
        en: "Sandwiches",
        ar: "ساندوتشات",
        DISH: ["hot dog", "هوت دوج", "هوت دوغ"],
        FORMAT: [
            "sandwich", "sandwitch", "sub", "panini", "wrap", "toast",
            "ساندوتش", "ساندوتشات", "سندوتش", "سندوتشات", "ساندويتش", "ساندويتشات", "سندويتش",
            "سندويتشات", "ساندويش", "سندويش", "سندويشات", "سندوشات", "بانيني", "راب", "رابز",
            "توست", "تورتيلا",
        ],
    }
    burgers {
        en: "Burgers",
        ar: "برجر",
        DISH: [
            "burger", "hamburger", "cheeseburger", "slider",
            "برجر", "برغر", "بورجر", "بيرجر", "برجرات", "همبرجر", "همبورجر",
        ],
    }
    pizza {
        en: "Pizza",
        ar: "بيتزا",
        DISH: ["pizza", "pizzeria", "بيتزا", "بيزا", "بيتزات"],
    }
    pasta {
        en: "Pasta",
        ar: "باستا",
        DISH: [
            "pasta", "spaghetti", "macaroni", "penne", "fettuccine", "lasagna", "lasagne",
            "noodle",
            "باستا", "مكرونة", "مكرونات", "معكرونة", "اسباجتي", "سباجيتي", "سباغيتي", "لازانيا",
            "فيتوتشيني", "نودلز",
        ],
    }
    salads {
        en: "Salads",
        ar: "سلطات",
        DISH: ["salad", "سلطة", "سلطات", "سلاطة", "سلاطات"],
    }
    soups {
        en: "Soups",
        ar: "شوربة",
        DISH: ["soup", "شوربة", "شوربات", "شربة", "حساء"],
    }
    appetizers {
        en: "Appetizers",
        ar: "مقبلات",
        DISH: [
            "appetizer", "appetiser", "starter", "mezze", "mezza", "meze",
            "مقبلات", "مزة", "مازة", "ابيتايزر", "ستارتر",
        ],
    }
    fries {
        en: "Fries & sides",
        ar: "بطاطس",
        DISH: [
            "fries", "french fries", "wedges", "potato",
            "بطاطس", "بطاطا", "بطاطس مقلية", "فرايز", "ويدجز",
        ],
        GENERIC: [
            "side", "side dish", "side order",
            "اطباق جانبية", "طبق جانبي", "جانبية", "سايد", "سايدز",
        ],
    }
    mains {
        en: "Main dishes",
        ar: "أطباق رئيسية",
        GENERIC: [
            "main", "main course", "main dish", "entree", "dish", "plate",
            "اطباق رئيسية", "طبق رئيسي", "وجبات رئيسية", "رئيسي", "رئيسية", "اطباق", "طبق",
        ],
    }
    meals {
        en: "Meals & combos",
        ar: "وجبات",
        TRAIT: ["lunch", "dinner", "غداء", "عشاء"],
        GENERIC: [
            "meal", "combo", "combo meal", "value meal", "box", "platter", "food",
            "وجبة", "وجبات", "كومبو", "كومبوهات", "بوكس", "بوكسات", "ماكولات", "اكل", "اكلات",
        ],
    }
    chicken {
        en: "Chicken",
        ar: "فراخ",
        DISH: [
            "wing", "chicken wing", "strips", "tenders", "broasted",
            "اجنحة", "وينجز", "ستربس", "بانيه", "بروست", "بروستد",
        ],
        TRAIT: ["chicken", "فراخ", "دجاج", "تشيكن"],
    }
    grills {
        en: "Grills",
        ar: "مشويات",
        DISH: [
            "grill", "grilled", "bbq", "barbecue", "barbeque", "kebab", "kabab", "kofta",
            "skewer", "steak",
            "مشويات", "مشاوي", "مشوي", "كباب", "كفتة", "شيش", "ستيك", "ريش",
        ],
        TRAIT: ["meat", "beef", "lamb", "لحوم", "لحم", "لحمة", "بيف"],
    }
    seafood {
        en: "Seafood",
        ar: "مأكولات بحرية",
        TRAIT: [
            "seafood", "sea food", "fish", "shrimp", "prawn", "calamari", "salmon", "tuna",
            "ماكولات بحرية", "بحريات", "اسماك", "سمك", "جمبري", "كاليماري", "تونة", "سلمون",
            "سي فود", "سيفود", "فواكه البحر",
        ],
    }
    shawarma {
        en: "Shawarma",
        ar: "شاورما",
        DISH: ["shawarma", "shawerma", "shawrma", "شاورما", "شاورمة", "شورما"],
    }
    feteer {
        en: "Feteer & pies",
        ar: "فطير",
        DISH: [
            "feteer", "fateer", "fiteer", "pie", "hawawshi",
            "فطير", "فطيرة", "فطاير", "فطير مشلتت", "مشلتت", "حواوشي",
        ],
    }
    foul_falafel {
        en: "Foul & falafel",
        ar: "فول وطعمية",
        DISH: [
            "foul", "ful", "falafel", "taameya", "tameya",
            "فول", "طعمية", "فلافل",
        ],
    }
    tagines {
        en: "Tagines",
        ar: "طواجن",
        DISH: ["tagine", "tajine", "tagen", "casserole", "طاجن", "طواجن", "طاجين"],
    }
    sushi {
        en: "Sushi",
        ar: "سوشي",
        DISH: ["sushi", "maki", "sashimi", "nigiri", "سوشي", "ماكي", "ساشيمي"],
    }

    // ── The rest of a menu ──────────────────────────────────────────────
    kids {
        en: "Kids menu",
        ar: "وجبات الأطفال",
        TRAIT: ["kid", "child", "children", "junior", "اطفال", "كيدز"],
    }
    healthy {
        en: "Healthy",
        ar: "أكل صحي",
        TRAIT: [
            "healthy", "health", "diet", "keto", "vegan", "vegetarian",
            "صحي", "صحية", "دايت", "كيتو", "نباتي", "هيلثي", "فيجن",
        ],
    }
    fruit {
        en: "Fruit",
        ar: "فواكه",
        DISH: [
            "fruit", "fruit salad",
            "فواكه", "فاكهة", "فروت", "فروت سلاط", "فروت سالاد", "سلطة فواكه",
        ],
    }
    snacks {
        en: "Snacks",
        ar: "سناكس",
        DISH: [
            "snack", "chips", "crisps", "nuts", "popcorn",
            "سناكس", "سناك", "شيبسي", "شيبس", "مكسرات", "مقرمشات", "فشار", "تسالي",
        ],
    }
    sauces {
        en: "Sauces & dips",
        ar: "صوصات",
        DISH: ["sauce", "dip", "dressing", "صوص", "صوصات", "صلصة", "صلصات", "ديب"],
    }
    extras {
        en: "Extras & add-ons",
        ar: "إضافات",
        GENERIC: [
            "extra", "add on", "add ons", "addon", "add in", "topping", "modifier",
            "اضافات", "اضافة", "اكسترا", "اكستراز", "توبينج", "توبنج", "توبينجز", "زيادات",
            "زيادة",
        ],
    }
    offers {
        en: "Offers",
        ar: "عروض",
        GENERIC: [
            "offer", "deal", "promo", "promotion", "discount", "bundle",
            "عرض", "عروض", "اوفر", "اوفرات", "خصم", "خصومات", "بروموشن",
        ],
    }
    coffee_beans {
        en: "Coffee beans",
        ar: "بن",
        DISH: [
            "bean", "coffee bean", "whole bean", "ground coffee", "roasted coffee",
            "coffee roast", "roastery",
            "بن", "بن محوج", "بن سادة", "بن مطحون", "قهوة مطحونة", "حبوب القهوة", "حبوب بن",
            "محمصة",
        ],
    }
    retail {
        en: "Retail & gifts",
        ar: "منتجات وهدايا",
        DISH: [
            "retail", "merchandise", "merch", "gift", "gift card", "tool", "equipment",
            "accessory", "mug", "tumbler", "machine",
            "هدايا", "هدية", "ادوات", "اكسسوارات", "مج", "مجات", "ماكينات", "ماكينة", "جيفت",
        ],
        GENERIC: ["product", "منتجات", "منتج"],
    }
    shisha {
        en: "Shisha",
        ar: "شيشة",
        DISH: [
            "shisha", "sheesha", "hookah", "argileh", "argila", "nargile",
            "شيشة", "ارجيلة", "نرجيلة", "معسل",
        ],
    }
}

/// The filler words: they are read past, and never count as a word that
/// was not understood. Folded like every other word.
pub(crate) const FILLERS: &[&str] = &[
    // English
    "the",
    "a",
    "an",
    "of",
    "for",
    "with",
    "by",
    "in",
    "on",
    "to",
    "our",
    "your",
    "my",
    "own",
    "all",
    "more",
    "other",
    "new",
    "special",
    "specialty",
    "speciality",
    "signature",
    "classic",
    "premium",
    "fresh",
    "homemade",
    "house",
    "best",
    "seller",
    "selling",
    "top",
    "favorite",
    "favourite",
    "original",
    "traditional",
    "mini",
    "large",
    "big",
    "small",
    "regular",
    "menu",
    "section",
    "category",
    "selection",
    "collection",
    "corner",
    "bar",
    "station",
    "time",
    "zone",
    "world",
    "lover",
    "list",
    "item",
    "choice",
    "option",
    "type",
    "variety",
    "assorted",
    "mix",
    "mixed",
    "create",
    "build",
    "make",
    "pick",
    "choose",
    "daily",
    "seasonal",
    "season",
    "summer",
    "winter",
    "ramadan",
    "limited",
    "edition",
    "gourmet",
    "savory",
    "savoury",
    "spicy",
    "egyptian",
    "italian",
    "french",
    "turkish",
    "american",
    "arabic",
    "oriental",
    "eastern",
    "western",
    "lebanese",
    "syrian",
    "mexican",
    "asian",
    "chinese",
    "japanese",
    "indian",
    "english",
    "spanish",
    "greek",
    "no",
    "family",
    "sharing",
    // Arabic
    "قسم",
    "قائمة",
    "منيو",
    "مينو",
    "اصناف",
    "صنف",
    "انواع",
    "نوع",
    "جديد",
    "جديدة",
    "خاص",
    "خاصة",
    "مميز",
    "مميزة",
    "سبيشيال",
    "سبيشل",
    "فريش",
    "طازج",
    "طازة",
    "طازجة",
    "بلدي",
    "مصري",
    "مصرية",
    "ايطالي",
    "ايطالية",
    "فرنسي",
    "فرنسية",
    "فرنساوي",
    "تركي",
    "تركية",
    "امريكي",
    "امريكية",
    "عربي",
    "عربية",
    "شرقي",
    "شرقية",
    "غربي",
    "غربية",
    "شامي",
    "سوري",
    "لبناني",
    "كلاسيك",
    "اصلي",
    "كبير",
    "صغير",
    "وسط",
    "ميني",
    "لارج",
    "من",
    "في",
    "على",
    "مع",
    "كل",
    "جميع",
    "اخرى",
    "اخر",
    "متنوعة",
    "متنوع",
    "مشكل",
    "مشكلة",
    "ركن",
    "بار",
    "كورنر",
    "تشكيلة",
    "مختارات",
    "اليوم",
    "يومي",
    "موسمي",
    "صيف",
    "صيفي",
    "شتاء",
    "شتوي",
    "رمضان",
    "عندنا",
    "حادق",
    "حادقة",
    "مالح",
    "حار",
    "سبايسي",
    "عائلي",
    "عائلية",
];

/// The kind with `key`, when the catalogue holds it.
pub fn kind(key: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.key == key)
}
