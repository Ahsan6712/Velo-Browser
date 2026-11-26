// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

import Foundation
import FoundationModels
import NaturalLanguage

struct TabInput: Codable {
    let index: Int
    let title: String
    let domain: String
}

struct OrganizerRequest: Codable {
    let existingFolders: [String]?
    let tabs: [TabInput]
}

struct TabGroupOutput: Codable {
    var name: String
    var icon: String
    var indices: [Int]
}

struct SemanticPrototype {
    let name: String
    let icon: String
    let anchorSentences: [String]
    let keywords: [String]
}

let kAllowedIcons: Set<String> = [
    "code.svg", "briefcase.svg", "book.svg", "chat.svg", "video.svg",
    "music.svg", "game-controller.svg", "basket.svg", "globe.svg",
    "mail.svg", "palette.svg", "stats-chart.svg", "terminal.svg",
    "wallet.svg", "flask.svg", "airplane.svg", "cloud.svg", "folder.svg",
    "school.svg", "rocket.svg", "cutlery.svg", "heart.svg", "page.svg"
]

let kPrototypes: [SemanticPrototype] = [
    SemanticPrototype(
        name: "Development",
        icon: "code.svg",
        anchorSentences: [
            "GitHub repository pull request commit software engineering code programming",
            "StackOverflow developer documentation API reference localhost debugging terminal"
        ],
        keywords: ["github", "gitlab", "stackoverflow", "localhost", "127.0.0.1", "vercel", "netlify", "cloudflare", "npm", "crates.io", "pypi", "docker", "kubernetes", "pull request", "commit", "compiler", "rust", "swift", "python", "typescript", "javascript", "react", "nextjs", "xcode"]
    ),
    SemanticPrototype(
        name: "AI & Research",
        icon: "flask.svg",
        anchorSentences: [
            "Artificial intelligence machine learning large language model neural network research paper arxiv",
            "ChatGPT Claude Gemini Perplexity HuggingFace prompt engineering deep learning"
        ],
        keywords: ["chatgpt", "openai", "claude.ai", "anthropic", "gemini.google", "perplexity", "huggingface", "arxiv", "kaggle", "pytorch", "tensorflow", "machine learning", "llm", "neural", "ollama", "deepmind"]
    ),
    SemanticPrototype(
        name: "Design & UI",
        icon: "palette.svg",
        anchorSentences: [
            "Figma UI UX design prototype typography color palette icon illustration vector graphics",
            "Dribbble Behance Canva Adobe creative design system Framer"
        ],
        keywords: ["figma", "dribbble", "behance", "canva", "framer", "spline", "unsplash", "pinterest", "font", "typography", "tailwind", "css", "color", "icon", "shader"]
    ),
    SemanticPrototype(
        name: "Work & Docs",
        icon: "briefcase.svg",
        anchorSentences: [
            "Notion workspace Google Docs spreadsheet presentation project management Linear Jira task",
            "Office productivity meeting notes roadmap documentation wiki"
        ],
        keywords: ["notion.so", "docs.google", "sheets.google", "slides.google", "drive.google", "linear.app", "jira", "atlassian", "trello", "asana", "monday.com", "airtable", "dropbox", "calendar.google", "zoom.us", "meet.google"]
    ),
    SemanticPrototype(
        name: "Mail & Inbox",
        icon: "mail.svg",
        anchorSentences: [
            "Email inbox messages Gmail Outlook ProtonMail compose mail"
        ],
        keywords: ["mail.google", "gmail", "outlook.", "proton.me", "fastmail", "icloud.com/mail", "hey.com", "inbox"]
    ),
    SemanticPrototype(
        name: "Video & Media",
        icon: "video.svg",
        anchorSentences: [
            "YouTube video streaming movie television show episode watch live stream Twitch Netflix"
        ],
        keywords: ["youtube.com", "youtu.be", "netflix.com", "twitch.tv", "vimeo.com", "disneyplus", "hulu", "max.com", "primevideo", "plex", "letterboxd"]
    ),
    SemanticPrototype(
        name: "Music & Audio",
        icon: "music.svg",
        anchorSentences: [
            "Spotify music playlist song album artist podcast audio radio SoundCloud Apple Music"
        ],
        keywords: ["spotify.com", "music.apple", "soundcloud.com", "bandcamp", "tidal.com", "last.fm", "podcast", "lofi", "lo-fi", "playlist", "radio"]
    ),
    SemanticPrototype(
        name: "Social & Chat",
        icon: "chat.svg",
        anchorSentences: [
            "Social media community discussion forum chat message thread Reddit Twitter Discord"
        ],
        keywords: ["reddit.com", "x.com", "twitter.com", "discord.com", "slack.com", "threads.net", "bsky.app", "mastodon", "instagram.com", "facebook.com", "linkedin.com", "whatsapp", "telegram", "messenger"]
    ),
    SemanticPrototype(
        name: "Reading & News",
        icon: "book.svg",
        anchorSentences: [
            "News article journalism blog post encyclopedia Wikipedia Substack Medium reading"
        ],
        keywords: ["wikipedia.org", "news.ycombinator", "substack.com", "medium.com", "nytimes.com", "bbc.", "theverge.com", "arstechnica.com", "wired.com", "techcrunch", "bloomberg", "reuters", "goodreads"]
    ),
    SemanticPrototype(
        name: "Shopping",
        icon: "basket.svg",
        anchorSentences: [
            "Online shopping store product price cart checkout order Amazon eBay"
        ],
        keywords: ["amazon.", "ebay.", "walmart.", "target.com", "aliexpress", "etsy.com", "shopify", "bestbuy", "newegg", "cart", "checkout"]
    ),
    SemanticPrototype(
        name: "Finance",
        icon: "stats-chart.svg",
        anchorSentences: [
            "Banking investment stock market crypto portfolio trading finance wallet"
        ],
        keywords: ["stripe.com", "paypal.com", "coinbase", "binance", "tradingview", "robinhood", "fidelity", "chase.com", "wise.com", "revolut", "yahoo.com/finance"]
    ),
    SemanticPrototype(
        name: "Gaming",
        icon: "game-controller.svg",
        anchorSentences: [
            "Video games Steam PlayStation Xbox Nintendo gaming wiki walkthrough esports"
        ],
        keywords: ["steampowered", "steamcommunity", "epicgames", "itch.io", "ign.com", "gamespot", "kotaku", "chess.com", "nexusmods", "roblox", "minecraft"]
    ),
    SemanticPrototype(
        name: "Travel & Maps",
        icon: "airplane.svg",
        anchorSentences: [
            "Travel flight hotel booking map directions vacation Airbnb"
        ],
        keywords: ["maps.google", "airbnb.", "booking.com", "expedia", "skyscanner", "kayak", "tripadvisor", "flight", "airline", "hotel"]
    ),
    SemanticPrototype(
        name: "Learning",
        icon: "school.svg",
        anchorSentences: [
            "University course lecture tutorial education homework syllabus Coursera Khan Academy"
        ],
        keywords: ["coursera", "edx.org", "udemy", "khanacademy", "canvas", "blackboard", "duolingo", "leetcode", "tutorial", "course", ".edu"]
    )
]

func inferIcon(forFolderName name: String, tabs: [TabInput]) -> String {
    let combined = (name + " " + tabs.map { "\($0.title) \($0.domain)" }.joined(separator: " ")).lowercased()
    for proto in kPrototypes {
        if proto.name.lowercased() == name.lowercased() ||
           proto.keywords.contains(where: { combined.contains($0) }) {
            return proto.icon
        }
    }
    return "folder.svg"
}

func extractDominantTopic(from tabs: [TabInput]) -> String? {
    let tagger = NLTagger(tagSchemes: [.nameTypeOrLexicalClass, .lemma])
    var counts: [String: Int] = [:]
    let stopWords: Set<String> = [
        "tab", "page", "home", "index", "new", "site", "web", "app", "online",
        "free", "official", "best", "top", "login", "sign", "dashboard", "untitled",
        "google", "search", "http", "https", "www", "com", "org", "net", "io"
    ]

    for tab in tabs {
        let text = tab.title
        tagger.string = text
        let range = text.startIndex..<text.endIndex
        tagger.enumerateTags(in: range, unit: .word, scheme: .nameTypeOrLexicalClass, options: [.omitPunctuation, .omitWhitespace, .joinNames]) { tag, tokenRange in
            guard let tag = tag else { return true }
            if tag == .noun || tag == .organizationName || tag == .placeName || tag == .personalName {
                let rawWord = String(text[tokenRange]).trimmingCharacters(in: .whitespacesAndNewlines)
                let lower = rawWord.lowercased()
                if lower.count >= 3 && !stopWords.contains(lower) {
                    let capitalized = rawWord.prefix(1).uppercased() + rawWord.dropFirst()
                    counts[capitalized, default: 0] += 1
                }
            }
            return true
        }
    }

    if let best = counts.max(by: { $0.value < $1.value }), best.value >= 2 {
        return best.key
    }
    return nil
}

func organizeWithNaturalLanguage(request: OrganizerRequest) -> [TabGroupOutput] {
    let tabs = request.tabs
    guard !tabs.isEmpty else { return [] }

    let useEmbeddings = ProcessInfo.processInfo.environment["ZEN_USE_NL_EMBEDDING"] == "1"
    let sentenceEmb: NLEmbedding? = useEmbeddings ? NLEmbedding.sentenceEmbedding(for: .english) : nil
    var buckets: [String: (icon: String, indices: [Int])] = [:]
    var unassignedPositions: [Int] = []

    for (pos, tab) in tabs.enumerated() {
        let fullText = "\(tab.title) \(tab.domain)"
        let lowerText = fullText.lowercased()

        // 1. Check existing folders first using keyword + NLEmbedding semantic distance
        if let existing = request.existingFolders, !existing.isEmpty {
            var bestExisting: String? = nil
            var bestDistance = 2.0
            for folder in existing {
                let folderLower = folder.lowercased()
                if lowerText.contains(folderLower) {
                    bestExisting = folder
                    break
                }
                if let emb = sentenceEmb {
                    let dist = emb.distance(between: fullText, and: folder)
                    if dist < 0.86 && dist < bestDistance {
                        bestDistance = dist
                        bestExisting = folder
                    }
                }
            }
            if let matched = bestExisting {
                var entry = buckets[matched] ?? (inferIcon(forFolderName: matched, tabs: [tab]), [])
                entry.indices.append(tab.index)
                buckets[matched] = entry
                continue
            }
        }

        // 2. Match against semantic prototypes via domain/keyword + NLEmbedding distance
        var matchedProto: SemanticPrototype? = nil
        for proto in kPrototypes {
            if proto.keywords.contains(where: { lowerText.contains($0) }) {
                matchedProto = proto
                break
            }
        }

        if matchedProto == nil, let emb = sentenceEmb {
            var bestDist = 2.0
            for proto in kPrototypes {
                for anchor in proto.anchorSentences {
                    let dist = emb.distance(between: fullText, and: anchor)
                    if dist < 0.90 && dist < bestDist {
                        bestDist = dist
                        matchedProto = proto
                    }
                }
            }
        }

        if let proto = matchedProto {
            var entry = buckets[proto.name] ?? (proto.icon, [])
            entry.indices.append(tab.index)
            buckets[proto.name] = entry
        } else {
            unassignedPositions.append(pos)
        }
    }

    // 3. Agglomerative clustering on remaining tabs via NLEmbedding neural distance & NLTagger topic extraction
    var visited = Set<Int>()
    for i in unassignedPositions {
        if visited.contains(i) { continue }
        visited.insert(i)
        var clusterPos = [i]
        let textI = "\(tabs[i].title) \(tabs[i].domain)"

        for j in unassignedPositions where !visited.contains(j) {
            let sameDomain = !tabs[i].domain.isEmpty && tabs[i].domain == tabs[j].domain
            let textJ = "\(tabs[j].title) \(tabs[j].domain)"
            let dist = sentenceEmb?.distance(between: textI, and: textJ) ?? 2.0
            if sameDomain || dist < 0.88 {
                visited.insert(j)
                clusterPos.append(j)
            }
        }

        let clusterTabs = clusterPos.map { tabs[$0] }
        let host = tabs[i].domain
            .replacingOccurrences(of: "^www\\.", with: "", options: .regularExpression)
            .split(separator: ".").first.map(String.init) ?? ""

        let folderName: String
        if let topic = extractDominantTopic(from: clusterTabs) {
            folderName = topic
        } else if !host.isEmpty && host != "about" && host != "chrome" {
            folderName = host.prefix(1).uppercased() + host.dropFirst()
        } else {
            folderName = "General"
        }

        let icon = inferIcon(forFolderName: folderName, tabs: clusterTabs)
        var entry = buckets[folderName] ?? (icon, [])
        entry.indices.append(contentsOf: clusterTabs.map { $0.index })
        buckets[folderName] = entry
    }

    return buckets.map { (key, val) in
        TabGroupOutput(name: key, icon: val.icon, indices: val.indices)
    }.sorted { ($0.indices.first ?? 0) < ($1.indices.first ?? 0) }
}

func extractJSONArray(from text: String) -> Data? {
    guard let start = text.firstIndex(of: "["),
          let end = text.lastIndex(of: "]"),
          start <= end else {
        return nil
    }
    return String(text[start...end]).data(using: .utf8)
}

func organizeWithAppleFoundationModel(request: OrganizerRequest) async throws -> [TabGroupOutput] {
    let model = SystemLanguageModel.default
    guard model.isAvailable else {
        throw NSError(domain: "ZenAppleAI", code: 1, userInfo: [NSLocalizedDescriptionKey: "FoundationModel unavailable"])
    }

    let existingHint: String
    if let existing = request.existingFolders, !existing.isEmpty {
        existingHint = "Existing folders to reuse when matching: \(existing.joined(separator: ", ")).\n"
    } else {
        existingHint = ""
    }

    let tabLines = request.tabs.map { tab in
        let cleanTitle = tab.title.replacingOccurrences(of: "[^a-zA-Z0-9 .,()-]", with: " ", options: .regularExpression)
        return "\(tab.index): \(cleanTitle) (\(tab.domain))"
    }.joined(separator: "\n")

    let session = LanguageModelSession(
        instructions: "You organize browser tabs into concise semantic folder names (1-2 words each) and output a JSON array only."
    )
    let prompt = """
    \(existingHint)Group these tabs into short folder names and return JSON ONLY in the format [{"name": "Dev", "icon": "code.svg", "indices": [0, 1]}]:
    \(tabLines)
    """

    let response = try await session.respond(to: prompt)
    guard let jsonData = extractJSONArray(from: response.content) else {
        throw NSError(domain: "ZenAppleAI", code: 2, userInfo: [NSLocalizedDescriptionKey: "Invalid JSON output"])
    }

    let decoded = try JSONDecoder().decode([TabGroupOutput].self, from: jsonData)
    let validIndices = Set(request.tabs.map { $0.index })
    var seenIndices = Set<Int>()
    var cleanedGroups: [TabGroupOutput] = []

    for group in decoded {
        let filtered = group.indices.filter { validIndices.contains($0) && !seenIndices.contains($0) }
        guard !filtered.isEmpty else { continue }
        filtered.forEach { seenIndices.insert($0) }
        let cleanName = group.name.trimmingCharacters(in: .whitespacesAndNewlines)
        let groupTabs = request.tabs.filter { filtered.contains($0.index) }
        let icon = kAllowedIcons.contains(group.icon) ? group.icon : inferIcon(forFolderName: cleanName, tabs: groupTabs)
        cleanedGroups.append(TabGroupOutput(
            name: cleanName.isEmpty ? "Folder" : cleanName,
            icon: icon,
            indices: filtered
        ))
    }

    let missingTabs = request.tabs.filter { !seenIndices.contains($0.index) }
    if !missingTabs.isEmpty {
        let fallbackGroups = organizeWithNaturalLanguage(
            request: OrganizerRequest(existingFolders: cleanedGroups.map { $0.name }, tabs: missingTabs)
        )
        for fg in fallbackGroups {
            if let idx = cleanedGroups.firstIndex(where: { $0.name.caseInsensitiveCompare(fg.name) == .orderedSame }) {
                cleanedGroups[idx].indices.append(contentsOf: fg.indices)
            } else {
                cleanedGroups.append(fg)
            }
        }
    }

    guard !cleanedGroups.isEmpty else {
        throw NSError(domain: "ZenAppleAI", code: 3, userInfo: [NSLocalizedDescriptionKey: "No groups produced"])
    }
    return cleanedGroups
}

@main
struct ZenAppleAIOrganizerMain {
    static func main() async {
        let inputData = FileHandle.standardInput.readDataToEndOfFile()
        guard !inputData.isEmpty,
              let request = try? JSONDecoder().decode(OrganizerRequest.self, from: inputData),
              !request.tabs.isEmpty else {
            print("[]")
            return
        }

        let groups: [TabGroupOutput]
        if ProcessInfo.processInfo.environment["ZEN_USE_SLOW_LLM"] == "1" {
            do {
                groups = try await organizeWithAppleFoundationModel(request: request)
            } catch {
                groups = organizeWithNaturalLanguage(request: request)
            }
        } else {
            groups = organizeWithNaturalLanguage(request: request)
        }

        if let outData = try? JSONEncoder().encode(groups),
           let outString = String(data: outData, encoding: .utf8) {
            print(outString)
        } else {
            print("[]")
        }
    }
}
