// SPDX-License-Identifier: AGPL-3.0-only

#if UNDOCUMENTED_SENSORS
import Foundation
import IOKit

final class UndocumentedSensors {
    private let temperatures: HIDTemperatureSensors?

    init() {
        temperatures = HIDTemperatureSensors()
    }

    func gpuPercent() -> Double? {
        AcceleratorUtilization.read()
    }

    func temperatureCelsius() -> Double? {
        temperatures?.chipTemperature()
    }
}

private enum AcceleratorUtilization {
    static func read() -> Double? {
        var iterator: io_iterator_t = 0
        let matching = IOServiceMatching("IOAccelerator")
        guard IOServiceGetMatchingServices(kIOMainPortDefault, matching, &iterator) == KERN_SUCCESS else {
            return nil
        }
        defer { IOObjectRelease(iterator) }
        return firstPlausibleUtilization(in: iterator)
    }

    private static func firstPlausibleUtilization(in iterator: io_iterator_t) -> Double? {
        while true {
            let service = IOIteratorNext(iterator)
            guard service != 0 else { return nil }
            defer { IOObjectRelease(service) }
            if let percent = SensorFilter.gpuPercent(utilization(of: service)) {
                return percent
            }
        }
    }

    private static func utilization(of service: io_object_t) -> Double? {
        let key = "PerformanceStatistics" as CFString
        let statistics = IORegistryEntryCreateCFProperty(service, key, kCFAllocatorDefault, 0)
        let properties = statistics?.takeRetainedValue() as? [String: Any]
        return properties?["Device Utilization %"] as? Double
    }
}

private struct HIDEventSystemFunctions {
    typealias CreateClient = @convention(c) (CFAllocator?) -> UnsafeRawPointer?
    typealias SetMatching = @convention(c) (UnsafeRawPointer, CFDictionary) -> Void
    typealias CopyServices = @convention(c) (UnsafeRawPointer) -> UnsafeRawPointer?
    typealias CopyProperty = @convention(c) (UnsafeRawPointer, CFString) -> UnsafeRawPointer?
    typealias CopyEvent = @convention(c) (UnsafeRawPointer, Int64, Int32, Int64) -> UnsafeRawPointer?
    typealias FloatValue = @convention(c) (UnsafeRawPointer, UInt32) -> Double

    private static let frameworkPath = "/System/Library/Frameworks/IOKit.framework/IOKit"

    let createClient: CreateClient
    let setMatching: SetMatching
    let copyServices: CopyServices
    let copyProperty: CopyProperty
    let copyEvent: CopyEvent
    let floatValue: FloatValue

    init?() {
        guard let handle = dlopen(Self.frameworkPath, RTLD_LAZY),
              let createClient = Self.symbol(handle, "IOHIDEventSystemClientCreate", CreateClient.self),
              let setMatching = Self.symbol(handle, "IOHIDEventSystemClientSetMatching", SetMatching.self),
              let copyServices = Self.symbol(handle, "IOHIDEventSystemClientCopyServices", CopyServices.self),
              let copyProperty = Self.symbol(handle, "IOHIDServiceClientCopyProperty", CopyProperty.self),
              let copyEvent = Self.symbol(handle, "IOHIDServiceClientCopyEvent", CopyEvent.self),
              let floatValue = Self.symbol(handle, "IOHIDEventGetFloatValue", FloatValue.self)
        else { return nil }
        self.createClient = createClient
        self.setMatching = setMatching
        self.copyServices = copyServices
        self.copyProperty = copyProperty
        self.copyEvent = copyEvent
        self.floatValue = floatValue
    }

    private static func symbol<Function>(
        _ handle: UnsafeMutableRawPointer,
        _ name: String,
        _ type: Function.Type
    ) -> Function? {
        guard let pointer = dlsym(handle, name) else { return nil }
        return unsafeBitCast(pointer, to: type)
    }
}

private final class HIDTemperatureSensors {
    private static let usagePage = 0xff00
    private static let usage = 5
    private static let temperatureEventType: Int64 = 15
    private static let temperatureField: UInt32 = 15 << 16

    private let functions: HIDEventSystemFunctions
    private let client: AnyObject
    private let services: CFArray
    private let dieServices: [UnsafeRawPointer]

    init?() {
        guard let functions = HIDEventSystemFunctions(),
              let client = adopt(functions.createClient(nil)),
              let services = Self.matchedServices(client: client, functions: functions)
        else { return nil }
        self.functions = functions
        self.client = client
        self.services = services
        self.dieServices = Self.dieServices(in: services, functions: functions)
    }

    func chipTemperature() -> Double? {
        SensorFilter.chipTemperature(dieServices.compactMap { dieTemperature(of: $0) })
    }

    private static func matchedServices(client: AnyObject, functions: HIDEventSystemFunctions) -> CFArray? {
        let matching = ["PrimaryUsagePage": usagePage, "PrimaryUsage": usage] as CFDictionary
        functions.setMatching(opaque(client), matching)
        return functions.copyServices(opaque(client)).map { Unmanaged<CFArray>.fromOpaque($0).takeRetainedValue() }
    }

    private static func dieServices(in services: CFArray, functions: HIDEventSystemFunctions) -> [UnsafeRawPointer] {
        (0..<CFArrayGetCount(services)).compactMap { index -> UnsafeRawPointer? in
            guard let service = CFArrayGetValueAtIndex(services, index),
                  let name = productName(of: service, functions: functions),
                  SensorFilter.isDieSensor(name)
            else { return nil }
            return service
        }
    }

    private static func productName(of service: UnsafeRawPointer, functions: HIDEventSystemFunctions) -> String? {
        adopt(functions.copyProperty(service, "Product" as CFString)) as? String
    }

    private func dieTemperature(of service: UnsafeRawPointer) -> Double? {
        guard let event = adopt(functions.copyEvent(service, Self.temperatureEventType, 0, 0)) else { return nil }
        return withExtendedLifetime(event) {
            functions.floatValue(opaque(event), Self.temperatureField)
        }
    }
}

private func adopt(_ pointer: UnsafeRawPointer?) -> AnyObject? {
    pointer.map { Unmanaged<AnyObject>.fromOpaque($0).takeRetainedValue() }
}

private func opaque(_ object: AnyObject) -> UnsafeRawPointer {
    UnsafeRawPointer(Unmanaged.passUnretained(object).toOpaque())
}
#else
final class UndocumentedSensors {
    func gpuPercent() -> Double? {
        nil
    }

    func temperatureCelsius() -> Double? {
        nil
    }
}
#endif
