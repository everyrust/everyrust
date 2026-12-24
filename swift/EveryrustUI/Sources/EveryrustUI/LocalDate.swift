import Foundation

/// A day in the calendar, without a time zone. In JSON it is `2026-12-24`.
public struct LocalDate: Equatable, Sendable {
    public let year: Int
    public let month: Int
    public let day: Int

    public init(year: Int, month: Int, day: Int) {
        self.year = year
        self.month = month
        self.day = day
    }
}

/// A time of the day, without a time zone. In JSON it is `14:30`.
public struct LocalTime: Equatable, Sendable {
    public let hour: Int
    public let minute: Int

    public init(hour: Int, minute: Int) {
        self.hour = hour
        self.minute = minute
    }
}

/// Rust counts in this calendar, also if the user has another one. The views still show the
/// user's.
private var calendar: Calendar {
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = .current
    return calendar
}

extension LocalDate {
    /// The day of `date` where the user is.
    init(_ date: Date) {
        let parts = calendar.dateComponents([.year, .month, .day], from: date)
        self.init(year: parts.year!, month: parts.month!, day: parts.day!)
    }

    /// Noon of this day, because in some places a day has no midnight.
    var date: Date {
        calendar.date(from: DateComponents(year: year, month: month, day: day, hour: 12))!
    }
}

extension LocalTime {
    /// The time of `date` where the user is.
    init(_ date: Date) {
        let parts = calendar.dateComponents([.hour, .minute], from: date)
        self.init(hour: parts.hour!, minute: parts.minute!)
    }

    /// This time on a day on which no clock is changed.
    var date: Date {
        calendar.date(
            from: DateComponents(year: 2001, month: 1, day: 1, hour: hour, minute: minute))!
    }
}

/// The numbers in a text such as `2026-12-24`.
private func numbers(_ decoder: any Decoder, separator: Character, count: Int) throws -> [Int] {
    let container = try decoder.singleValueContainer()
    let text = try container.decode(String.self)
    let numbers = text.split(separator: separator).compactMap { Int($0) }
    guard numbers.count == count else {
        throw DecodingError.dataCorruptedError(
            in: container, debugDescription: "not a date or time: \(text)")
    }
    return numbers
}

extension LocalDate: Codable {
    public init(from decoder: any Decoder) throws {
        let parts = try numbers(decoder, separator: "-", count: 3)
        self.init(year: parts[0], month: parts[1], day: parts[2])
    }

    public func encode(to encoder: any Encoder) throws {
        var container = encoder.singleValueContainer()
        try container.encode(String(format: "%04d-%02d-%02d", year, month, day))
    }
}

extension LocalTime: Codable {
    public init(from decoder: any Decoder) throws {
        let parts = try numbers(decoder, separator: ":", count: 2)
        self.init(hour: parts[0], minute: parts[1])
    }

    public func encode(to encoder: any Encoder) throws {
        var container = encoder.singleValueContainer()
        try container.encode(String(format: "%02d:%02d", hour, minute))
    }
}
