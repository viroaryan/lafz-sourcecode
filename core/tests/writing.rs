use lafz_core::format::*;

fn w(raw: &str, script: Script, tone: Tone) -> String {
    format(raw, &Options { script, tone, ..Default::default() }).text
}
fn check(script: Script, tone: Tone, cases: &[(&str, &str)]) {
    let bad: Vec<String> = cases.iter().filter_map(|(a, b)| { let g = w(a, script, tone); (g != *b).then(|| std::format!("\n  in   {a}\n  got  {g}\n  want {b}")) }).collect();
    assert!(bad.is_empty(), "{} of {} wrong:{}", bad.len(), cases.len(), bad.concat());
}

#[test]
fn hinglish() {
    check(Script::Hinglish, Tone::Natural, &[
        ("यार कल की meeting cancel हो गई है तो presentation Monday को भेज देना.", "Yaar, kal ki meeting cancel ho gayi hai toh presentation Monday ko bhej dena."),
        ("मैंने client को email कर दिया है लेकिन उनका reply अभी तक नहीं आया.", "Maine client ko email kar diya hai, lekin unka reply abhi tak nahi aaya."),
        ("प्लीज मुझे रिपोर्ट का फाइनल वर्शन शाम 5 बजे तक सेंड कर दो.", "Please mujhe report ka final version shaam 5 baje tak send kar do."),
        ("Actually मुझे लगता है कि हमें deadline extend करनी चाहिए क्योंकि testing अभी pending है.", "Actually, mujhe lagta hai ki hume deadline extend karni chahiye, kyunki testing abhi pending hai."),
        ("क्या तुम कल office आ रहे हो.", "Kya tum kal office aa rahe ho?"),
        ("राहुल दिल्ली में है.", "Rahul Delhi mein hai."),
    ]);
}

#[test]
fn hindi() {
    check(Script::Hindi, Tone::Natural, &[
        ("नमस्ते, मैं कल सुबह 10 बजे आपके दफ़्तर आऊँगा. क्या आप उस समय मिल पाएंगे?", "नमस्ते, मैं कल सुबह 10 बजे आपके दफ़्तर आऊँगा। क्या आप उस समय मिल पाएँगे?"),
        ("मुझे 5,300 रुपये की ज़रूरत है.", "मुझे ₹5,300 की ज़रूरत है।"),
        ("अगर बारिश हुई तो हम घर पर रहेंगे.", "अगर बारिश हुई, तो हम घर पर रहेंगे।"),
        ("मुझे पता नहीं वो कब आएगा.", "मुझे पता नहीं वो कब आएगा।"),
        ("आप कब आ रहे हैं.", "आप कब आ रहे हैं?"),
        ("धीरे धीरे सब ठीक हो जाएगा.", "धीरे-धीरे सब ठीक हो जाएगा।"),
        ("मैं मैं कल साढ़े पाँच बजे आऊँगा.", "मैं कल 5:30 बजे आऊँगा।"),
        ("पच्चीस प्रतिशत लोग आए.", "25% लोग आए।"),
    ]);
}

#[test]
fn english() {
    check(Script::English, Tone::Natural, &[
        ("um so i think he don't know the answer", "So I think he doesn't know the answer."),
        ("could you please confirm the payment date.", "Could you please confirm the payment date?"),
        ("Hi Rahul, can you call me back.", "Hi Rahul, can you call me back?"),
        ("the budget is fifty thousand dollars and it grew twenty three percent.", "The budget is $50,000 and it grew 23%."),
        ("I waited for a hour but he did not came.", "I waited for an hour, but he did not come."),
        ("I called her but she was busy.", "I called her, but she was busy."),
        ("let's meet at 5 pm no wait 6 pm tomorrow", "Let's meet at 6 PM tomorrow."),
        ("The meeting is on Monday, sorry, Tuesday.", "The meeting is on Tuesday."),
        ("I should of told you we was late.", "I should have told you we were late."),
        ("I live here since 5 years.", "I live here for 5 years."),
        ("When I arrived, he was gone.", "When I arrived, he was gone."),
        ("Revenue grew by 23%, which is higher than what we expected.", "Revenue grew by 23%, which is higher than what we expected."),
        ("Hi, Rahul, I wanted to follow upon the invoice.", "Hi Rahul, I wanted to follow up on the invoice."),
        ("what time is it", "What time is it?"),
        ("What I need is sleep.", "What I need is sleep."),
        ("I have one dog.", "I have one dog."),
        ("Come in. In the end it works.", "Come in. In the end it works."),
        ("five plus three equals eight", "Five plus three equals eight."),
        ("5 plus 3 equals 8", "5 + 3 = 8."),
        ("I met her in may, and we may go to google in march", "I met her in May, and we may go to Google in March."),
    ]);
}

#[test]
fn voice_commands() {
    check(Script::English, Tone::Natural, &[
        ("Send the report to Priya at gmail.com, new line, and also call me at 987654321.", "Send the report to priya@gmail.com.\nAnd also call me at 987654321."),
        ("hello comma how are you question mark", "Hello, how are you?"),
        ("great job exclamation mark fire emoji", "Great job! 🔥"),
        ("he said open quote stop close quote", "He said \"stop\"."),
        ("use hashtag launch today", "Use #launch today."),
        ("I like red. I like blue. scratch that. I like green.", "I like red. I like green."),
        ("Please delete that file.", "Please delete that file."),
        ("add a comma here", "Add a comma here."),
        ("things to buy number one milk number two eggs number three bread", "Things to buy:\n1. Milk\n2. Eggs\n3. Bread"),
        ("Hi Rahul, new line I will be late today", "Hi Rahul,\nI will be late today."),
        ("visit www dot lafz dot com today", "Visit www.lafz.com today."),
        ("file underscore name is ready", "File_name is ready."),
    ]);
}

#[test]
fn tones() {
    check(Script::English, Tone::Formal, &[("hey i can't come, i'm gonna be late", "Hello, I cannot come, I am going to be late.")]);
    check(Script::English, Tone::Casual, &[("I am on my way.", "I'm on my way"), ("I have a car.", "I have a car")]);
    check(Script::English, Tone::Excited, &[("we won the match.", "We won the match!")]);
    check(Script::Hinglish, Tone::Casual, &[("मैं आ रहा हूँ.", "Main aa raha hoon")]);
}

#[test]
fn auto_script() {
    let s = |r: &str| format(r, &Options::default()).script;
    assert_eq!(s("आज मौसम बहुत अच्छा है."), Script::Hindi);
    assert_eq!(s("यार कल की meeting cancel हो गई."), Script::Hinglish);
    assert_eq!(s("प्लीज मुझे रिपोर्ट सेंड कर दो."), Script::Hinglish);
    assert_eq!(s("See you tomorrow."), Script::English);
}

#[test]
fn dictionary_and_snippets() {
    let e = |a: &str, b: &str| Entry { from: a.into(), to: b.into() };
    let o = Options { script: Script::Hinglish, words: vec![e("laughs, love's", "Lafz"), e("", "PayKaro")], snippets: vec![e("my address", "12 MG Road, Pune"), e("signature", "Regards,\nAryan")], ..Default::default() };
    assert_eq!(format("I use laughs and paykaro daily.", &o).text, "I use Lafz and PayKaro daily.");
    assert_eq!(format("signature.", &o).text, "Regards,\nAryan");
    assert_eq!(format("send it to my address.", &o).text, "Send it to 12 MG Road, Pune.");
}

#[test]
fn never_breaks() {
    for r in ["", " ", ".", "...", "comma", "new line", "scratch that", "at the rate", "number one", "।", "\n\n", "\"", "सॉरी", "5 no wait", "a", "🙂", "dot com", "first second third", "underscore"] {
        for s in [Script::Auto, Script::Hindi, Script::Hinglish, Script::English] {
            for t in [Tone::Natural, Tone::Formal, Tone::Casual, Tone::Excited] {
                w(r, s, t);
            }
        }
    }
}

/// The examples that the Tone page shows are what the app really writes.
#[test]
fn tone_page_samples() {
    let say = "Hey Priya, I'm running late, I'll join at five thirty pm.";
    for (tone, want) in [
        (Tone::Formal, "Hello Priya, I am running late, I will join at 5:30 PM."),
        (Tone::Natural, "Hey Priya, I'm running late, I'll join at 5:30 PM."),
        (Tone::Casual, "Hey Priya, I'm running late, I'll join at 5:30 PM"),
        (Tone::Excited, "Hey Priya, I'm running late, I'll join at 5:30 PM!"),
    ] {
        let got = format(say, &Options { script: Script::English, tone, ..Default::default() }).text;
        assert_eq!(got, want, "{tone:?}");
    }
}

#[test]
fn thousands_in_digits() {
    check(Script::Hinglish, Tone::Natural, &[
        ("मुझे 25 हज़ार रुपये ट्रांसफर कर दो.", "Mujhe ₹25,000 transfer kar do."),
        ("कुल 2 लाख 50 हज़ार लगेंगे.", "Kul 2 lakh 50 hazaar lagenge."),
    ]);
    check(Script::Hindi, Tone::Natural, &[("मेले में 5 हज़ार 300 लोग आए.", "मेले में 5,300 लोग आए।")]);
    check(Script::English, Tone::Natural, &[("We sold 40 thousand units.", "We sold 40,000 units.")]);
}

#[test]
fn slips_in_english() {
    check(Script::English, Tone::Natural, &[
        ("He go to school every day.", "He goes to school every day."),
        ("She is waiting for you since 2 hours.", "She has been waiting for you for 2 hours."),
        ("I have two brother.", "I have two brothers."),
        ("One of my friend is coming.", "One of my friends is coming."),
        ("I have went there before.", "I have gone there before."),
        ("She doesn't knows him.", "She doesn't know him."),
        ("Its raining, so your going to be late.", "It's raining, so you're going to be late."),
        ("Your welcome.", "You're welcome."),
        ("This is better then that.", "This is better than that."),
        ("He said me to wait.", "He told me to wait."),
        ("Please reply me by today evening.", "Please reply to me by this evening."),
        ("I can able to do it.", "I can do it."),
        ("I will able to do it.", "I will be able to do it."),
        ("There are to many peoples.", "There are too many people."),
        ("The company changed its building.", "The company changed its building."),
        ("Did he go home?", "Did he go home?"),
        ("Let it go.", "Let it go."),
        ("I will make him go.", "I will make him go."),
        ("Does she have a car?", "Does she have a car?"),
        ("A two year old boy came, then he left.", "A two year old boy came, then he left."),
        ("If it helps, let me know.", "If it helps, let me know."),
        ("He doesn't know nothing about it.", "He doesn't know anything about it."),
        ("She go to school yesterday.", "She went to school yesterday."),
        ("I have sent the file yesterday.", "I sent the file yesterday."),
        ("They play cricket two days ago.", "They played cricket two days ago."),
        ("I have worked here since last year.", "I have worked here since last year."),
        ("Did you go there yesterday?", "Did you go there yesterday?"),
        ("I know he came yesterday.", "I know he came yesterday."),
        ("I think yesterday was better.", "I think yesterday was better."),
        ("I want the file you sent yesterday.", "I want the file you sent yesterday."),
        ("Can you tell me what you see yesterday?", "Can you tell me what you see yesterday?"),
    ]);
}

#[test]
fn slips_in_hindi() {
    check(Script::Hindi, Tone::Natural, &[
        ("मुझे लगता है की वो आएगा.", "मुझे लगता है कि वो आएगा।"),
        ("में कल घर जाउंगा.", "मैं कल घर जाऊँगा।"),
        ("हम लोग कल जा रहे है.", "हम लोग कल जा रहे हैं।"),
        ("मैं अभी खाना खा रहा है.", "मैं अभी खाना खा रहा हूँ।"),
        ("मुझे नही पता.", "मुझे नहीं पता।"),
        ("राम की किताब मेज पर है.", "राम की किताब मेज पर है।"),
        ("आपका नाम क्या है.", "आपका नाम क्या है?"),
        ("मैं जानता हूँ कि वह सही है.", "मैं जानता हूँ कि वह सही है।"),
    ]);
}

#[test]
fn typed_text_is_put_right() {
    let c = |s: &str| lafz_core::compose::correct(s, &Options::default());
    for (a, b) in [
        ("mai kal nhi aaunga kyuki mujhe kaam h", "Main kal nahi aaunga, kyunki mujhe kaam hai."),
        ("i dont think he will come tommorow becuase its raining", "I don't think he will come tomorrow because it's raining."),
        ("aap kaise ho sab thik hai na", "Aap kaise ho? Sab theek hai na?"),
        ("मे कल नही आउंगा", "मैं कल नहीं आऊँगा।"),
        ("Send it to rahul@gmail.com by 5:30 PM.", "Send it to rahul@gmail.com by 5:30 PM."),
        ("I met Priya at Haldiram's.", "I met Priya at Haldiram's."),
    ] { assert_eq!(c(a), b); }
}

#[test]
fn run_on_speech_gets_its_stops() {
    check(Script::English, Tone::Natural, &[
        ("thanks for your help i really appreciate it", "Thanks for your help. I really appreciate it."),
        ("hey are you free tonight i was thinking we could grab dinner", "Hey, are you free tonight? I was thinking we could grab dinner."),
        ("can we reschedule to next friday i have a doctor's appointment", "Can we reschedule to next Friday? I have a doctor's appointment."),
        ("how are you i am fine", "How are you? I am fine."),
        ("sorry i'm late traffic was terrible", "Sorry, I'm late. Traffic was terrible."),
        ("i am going to the store do you need anything", "I am going to the store. Do you need anything?"),
        ("hello sir i am sending you the file please check", "Hello sir, I am sending you the file. Please check."),
        ("if you need anything call me", "If you need anything, call me."),
        ("when you reach home text me", "When you reach home, text me."),
        ("oh my god i can't believe it", "Oh my god, I can't believe it."),
        // one sentence stays one
        ("tom was so tired he couldn't walk any more", "Tom was so tired he couldn't walk any more."),
        ("tonight is a night i won't ever forget", "Tonight is a night I won't ever forget."),
        ("let me know if you have any questions", "Let me know if you have any questions."),
        ("i think tomorrow we will go to the market", "I think tomorrow we will go to the market."),
    ]);
    check(Script::Hinglish, Tone::Natural, &[
        ("क्या हुआ सब ठीक है ना.", "Kya hua? Sab theek hai na?"),
        ("जल्दी आओ हम wait कर रहे हैं.", "Jaldi aao, hum wait kar rahe hain."),
        ("अच्छा सुनो मेरा laptop खराब हो गया है.", "Accha suno, mera laptop kharab ho gaya hai."),
        ("जब तुम free हो तब call करना.", "Jab tum free ho, tab call karna."),
        ("please इसको approve कर दीजिए thank you.", "Please isko approve kar dijiye. Thank you."),
        ("मुझे नहीं लगता वो आएगा.", "Mujhe nahi lagta wo aayega."),
    ]);
    check(Script::Hindi, Tone::Natural, &[
        ("क्या आप मेरी मदद कर सकते हैं मुझे रास्ता नहीं पता.", "क्या आप मेरी मदद कर सकते हैं? मुझे रास्ता नहीं पता।"),
        ("नहीं मैं नहीं आऊंगा.", "नहीं, मैं नहीं आऊँगा।"),
        ("यह बहुत अच्छा है धन्यवाद.", "यह बहुत अच्छा है। धन्यवाद।"),
        ("पूछने के लिए धन्यवाद.", "पूछने के लिए धन्यवाद।"),
        ("मैं समझता हूं तुम क्यों नहीं जाना चाहते.", "मैं समझता हूँ तुम क्यों नहीं जाना चाहते।"),
        ("ऐसे कैसे हो सकता है.", "ऐसे कैसे हो सकता है?"),
        ("जवाब क्या होगा मुझे पता है.", "जवाब क्या होगा मुझे पता है।"),
    ]);
}

#[test]
fn slips_of_the_tongue() {
    check(Script::English, Tone::Natural, &[
        ("what you are doing", "What are you doing?"),
        ("why he is not coming", "Why is he not coming?"),
        ("do you know where is he", "Do you know where he is?"),
        ("tell me what is your name", "Tell me what your name is."),
        ("i am having two brothers", "I have two brothers."),
        ("i am having lunch", "I am having lunch."),
        ("he is more taller than me", "He is taller than me."),
        ("i look forward to meet you", "I look forward to meeting you."),
        ("everyone are here", "Everyone is here."),
        ("there is many problems", "There are many problems."),
        ("i seen him yesterday", "I saw him yesterday."),
        ("he suggested me to go", "He suggested that I go."),
        ("i have been living here from 2015", "I have been living here since 2015."),
        ("he told that he is busy", "He said that he is busy."),
        ("although it was raining but we went out", "Although it was raining, we went out."),
        ("me and rahul went to the market yesterday", "Rahul and I went to the market yesterday."),
        ("the doctor is issuing a note saying that Tom can't work for two weeks.", "The doctor is issuing a note saying that Tom can't work for two weeks."),
        ("Number three: book the tickets.", "Number three: book the tickets."),
        ("i have three book.", "I have three books."),
        ("i am waiting here for two hours.", "I have been waiting here for two hours."),
        ("tom is going to stay for three days", "Tom is going to stay for three days."),
        ("may i speak to Mr. Sato?", "May I speak to Mr. Sato?"),
        ("had she known it she would not have accepted it.", "Had she known it she would not have accepted it."),
    ]);
    check(Script::Hindi, Tone::Natural, &[
        ("हम जा रहा है.", "हम जा रहे हैं।"),
        ("वो लोग आ रहा है.", "वो लोग आ रहे हैं।"),
        ("तुम क्या कर रहे है.", "तुम क्या कर रहे हो?"),
        ("मेरे को जाना है.", "मुझे जाना है।"),
    ]);
}

#[test]
fn numbers_said_digit_by_digit() {
    check(Script::English, Tone::Natural, &[
        ("call me on nine eight seven six five four three two one zero", "Call me on 9876543210."),
        ("the budget is 50,00.", "The budget is 50,000."),
        ("the budget is 5,000.", "The budget is 5,000."),
        ("one two three four five six", "One two three four five six."),
    ]);
}
