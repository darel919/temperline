// SPDX-License-Identifier: AGPL-3.0-only

import AudioToolbox
import CoreMedia
import TemperlineRust

enum AudioSampleError: Error {
    case format
    case buffer
}

enum AudioSamples {
    static func format(for info: AudioInfo) throws -> CMAudioFormatDescription {
        var description = AudioStreamBasicDescription()
        description.mSampleRate = Float64(info.sampleRate)
        description.mChannelsPerFrame = UInt32(info.channels)
        switch info.codec {
        case .ac3:
            description.mFormatID = kAudioFormatAC3
            description.mFramesPerPacket = 1536
        case .mpegLayer2:
            description.mFormatID = kAudioFormatMPEGLayer2
            description.mFramesPerPacket = 1152
        case .lpcm:
            let bytes = UInt32(info.bitsPerSample == 16 ? 2 : 3) * UInt32(info.channels)
            description.mFormatID = kAudioFormatLinearPCM
            description.mFormatFlags = kAudioFormatFlagIsSignedInteger | kAudioFormatFlagIsPacked
            description.mBitsPerChannel = info.bitsPerSample == 16 ? 16 : 24
            description.mBytesPerFrame = bytes
            description.mBytesPerPacket = bytes
            description.mFramesPerPacket = 1
        }
        var layout = AudioChannelLayout()
        layout.mChannelLayoutTag = layoutTag(channels: info.channels, codec: info.codec)
        var format: CMAudioFormatDescription?
        let status = CMAudioFormatDescriptionCreate(
            allocator: nil, asbd: &description, layoutSize: MemoryLayout<AudioChannelLayout>.size, layout: &layout,
            magicCookieSize: 0, magicCookie: nil, extensions: nil, formatDescriptionOut: &format)
        guard status == noErr, let format else { throw AudioSampleError.format }
        return format
    }

    private static func layoutTag(channels: Int, codec: AudioCodec) -> AudioChannelLayoutTag {
        let surround = codec == .ac3 ? kAudioChannelLayoutTag_MPEG_5_1_C : kAudioChannelLayoutTag_MPEG_5_1_A
        switch channels {
        case 1: return kAudioChannelLayoutTag_Mono
        case 2: return kAudioChannelLayoutTag_Stereo
        case 6: return surround
        default: return kAudioChannelLayoutTag_DiscreteInOrder | UInt32(channels)
        }
    }

    static func buffer(_ packet: RustAudioPacket, format: CMAudioFormatDescription) throws -> CMSampleBuffer {
        let block = try blockBuffer(packet.data)
        let time = CMTime(value: packet.time.numerator, timescale: CMTimeScale(packet.time.denominator))
        var sample: CMSampleBuffer?
        let isPCM = packet.format.codec == .lpcm
        var sizes = [isPCM ? packet.data.count / max(packet.samples, 1) : packet.data.count]
        var timing = CMSampleTimingInfo(
            duration: CMTime(value: CMTimeValue(isPCM ? 1 : packet.samples), timescale: CMTimeScale(packet.format.sampleRate)),
            presentationTimeStamp: time, decodeTimeStamp: .invalid)
        let status = CMSampleBufferCreateReady(
            allocator: nil, dataBuffer: block, formatDescription: format,
            sampleCount: isPCM ? packet.samples : 1, sampleTimingEntryCount: 1, sampleTimingArray: &timing,
            sampleSizeEntryCount: 1, sampleSizeArray: &sizes, sampleBufferOut: &sample)
        guard status == noErr, let sample else { throw AudioSampleError.buffer }
        return sample
    }

    private static func blockBuffer(_ bytes: [UInt8]) throws -> CMBlockBuffer {
        var block: CMBlockBuffer?
        CMBlockBufferCreateWithMemoryBlock(
            allocator: nil, memoryBlock: nil, blockLength: bytes.count, blockAllocator: nil,
            customBlockSource: nil, offsetToData: 0, dataLength: bytes.count,
            flags: kCMBlockBufferAssureMemoryNowFlag, blockBufferOut: &block)
        guard let block else { throw AudioSampleError.buffer }
        let status = bytes.withUnsafeBytes { raw in
            raw.baseAddress.map {
                CMBlockBufferReplaceDataBytes(with: $0, blockBuffer: block, offsetIntoDestination: 0, dataLength: raw.count)
            }
        }
        guard status == noErr else { throw AudioSampleError.buffer }
        return block
    }
}
