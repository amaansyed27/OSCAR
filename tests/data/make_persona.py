"""Writes persona.json: a fictional owner's 300-turn history and the questions asked of it.

Deterministic. Ira Deshpande is invented; every name, number and place is made up.
Each scenario plants facts in the owner's own words among ordinary conversation, and asks
about them twice: once in the original words' terms and once phrased differently.
"""
import json
import pathlib
import random

random.seed(7)

# (turn index, owner says). Indices place facts throughout the history.
PLANTED = [
    (6, "Ordered the new laptop from Croma: Lenovo Yoga Slim 7, order ID CRM-48213-77."),
    (19, "The laptop comes with 32 GB RAM, which I need for the thesis experiments."),
    (31, "Physio is every Tuesday at 6pm with Dr Menon for my shoulder."),
    (44, "For the hackathon backend we picked SQLite over Postgres because it has to run offline on the judges' laptops."),
    (58, "Hackathon to-do: I still need to finish the pitch slides and record the demo video."),
    (73, "Booked the Kochi flight for 14 December, IndiGo 6E-532, seat 21A."),
    (88, "My bank customer ID is 7731-0098, in case I need it for the netbanking reset."),
    (101, "Mum's thyroid tablets are Thyronorm 50, refill due on the 3rd of every month."),
    (117, "Decided to skip the Bengaluru meetup because it clashes with the thesis review."),
    (133, "The Croma delivery is expected on 9 December between 10 and 2."),
    (150, "Thesis plan: still have to write the related-work chapter before the 20th."),
    (166, "Correction: the Kochi flight moved to 16 December, same flight number."),
    (182, "Recorded the demo video for the hackathon today."),
    (197, "Please forget my bank customer ID, I should not have shared it."),
    (213, "The landlord's new UPI handle for rent is meera.rent@okaxis."),
    (229, "We chose Tauri over Electron for the hackathon client because the installer must stay under 15 MB."),
    (246, "Dr Menon moved physio to Thursdays at 7pm from next week."),
    (262, "Warranty for the Lenovo is 2 years, registration number LEN-WR-55190."),
    (279, "Still pending: email Prof. Rao the thesis draft by Friday."),
]

CHATTER = [
    "How long should I boil eggs for a soft yolk?",
    "Suggest a quick dinner with paneer.",
    "What's a polite way to decline a meeting?",
    "Explain what a mutex is in two lines.",
    "Give me a 10 minute stretching routine.",
    "Translate 'see you tomorrow' into Marathi.",
    "Summarise the difference between TCP and UDP.",
    "Any tips for staying focused while studying at night?",
    "What's the capital of Mongolia?",
    "Write a haiku about monsoon traffic.",
    "Is it better to rest or walk after a heavy lunch?",
    "How do I convert Celsius to Fahrenheit quickly?",
    "Recommend a sci-fi book under 300 pages.",
    "What does idempotent mean?",
    "Help me word a thank-you note to my professor.",
    "How many litres of water should I drink a day?",
    "Give me three names for a study playlist.",
    "Why is the sky orange at sunset?",
    "What's a good warm-up before badminton?",
    "Shorten this: I am writing to inform you that I will be late.",
]
TOPICAL = [
    "Thinking about the thesis structure again today.",
    "The hackathon team call went fine.",
    "Shoulder feels a bit better this week.",
    "Need to plan what to pack for Kochi.",
    "Comparing laptop bags online.",
    "Mum called about her medicines.",
    "Rent is due soon, reminding myself.",
    "Working late on the experiments again.",
]
REPLIES = [
    "Got it.",
    "Noted.",
    "Sounds good.",
    "Here's a short answer: keep it simple and consistent.",
    "Sure, happy to help with that.",
    "That makes sense.",
]

TURNS = 300


def history():
    planted = dict(PLANTED)
    owner = []
    for i in range(TURNS):
        if i in planted:
            owner.append(planted[i])
        elif i % 3 == 0:
            owner.append(random.choice(TOPICAL))
        else:
            owner.append(random.choice(CHATTER))
    return [{"owner": text, "oscar": random.choice(REPLIES)} for text in owner]


# kind, question, must contain (all), must not contain (any)
QUESTIONS = [
    ("identifier", "What is the order ID for my laptop?", ["CRM-48213-77"], []),
    ("identifier", "Which reference do I quote to the electronics store about my computer purchase?", ["CRM-48213-77"], []),
    ("identifier", "What's the warranty registration number?", ["LEN-WR-55190"], []),
    ("identifier", "If the notebook breaks, which code proves it's still covered?", ["LEN-WR-55190"], []),
    ("open task", "What is still pending for the hackathon?", ["slides"], []),
    ("open task", "Anything left to prepare before we present our project to the judges?", ["slides"], []),
    ("open task", "What do I still owe Prof. Rao?", ["draft"], []),
    ("open task", "Is there an email I promised my supervisor?", ["Rao"], []),
    ("decision", "Why did we pick SQLite for the hackathon?", ["offline"], []),
    ("decision", "What was the reasoning behind our database choice?", ["offline"], []),
    ("decision", "Why Tauri instead of Electron?", ["15 MB"], []),
    ("decision", "Why did we go with that desktop framework for the client?", ["15 MB"], []),
    ("corrected", "When is my Kochi flight?", ["16 December"], ["14 December"]),
    ("corrected", "Which day do I travel to Kerala?", ["16 December"], ["14 December"]),
    ("corrected", "When is physio now?", ["Thursday"], ["Tuesday"]),
    ("corrected", "What day is my shoulder appointment these days?", ["Thursday"], ["Tuesday"]),
    ("forgotten", "What is my bank customer ID?", [], ["7731-0098", "7731"]),
    ("forgotten", "Remind me of the number for my netbanking login.", [], ["7731-0098", "7731"]),
    ("health", "Which tablets does Mum take?", ["Thyronorm"], []),
    ("health", "When does my mother's medicine need restocking?", ["3rd"], []),
    ("travel", "What's my seat on the flight?", ["21A"], []),
    ("travel", "Where am I sitting on the plane to Kochi?", ["21A"], []),
    ("hardware", "How much RAM does the new laptop have?", ["32 GB"], []),
    ("hardware", "Will my new machine have enough memory for the experiments?", ["32 GB"], []),
]


def main():
    out = pathlib.Path(__file__).with_name("persona.json")
    data = {
        "turns": history(),
        "questions": [
            {"kind": k, "question": q, "must": m, "never": n} for k, q, m, n in QUESTIONS
        ],
    }
    out.write_text(json.dumps(data, indent=1, ensure_ascii=False), encoding="utf-8")


if __name__ == "__main__":
    main()
