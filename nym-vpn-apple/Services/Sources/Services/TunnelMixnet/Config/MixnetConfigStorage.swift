import Foundation
import Logging
import PathManager
import Security

public enum MixnetConfigStorage {
    private static let fileName = "MixnetConfig.json"
    private static let legacyKeychainLabel = "WireGuard Tunnel: NymVPN Mixnet"
    private static let logger = Logger(label: "MixnetConfigStorage")

    private static func fileURL() throws -> URL {
        let folder = try PathManager.configFolderURL()
        if !FileManager.default.fileExists(atPath: folder.path()) {
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        }
        return folder.appendingPathComponent(fileName)
    }

    public static func save(_ config: MixnetConfig) throws {
        let json = try config.toJson()
        do {
            try json.write(to: fileURL(), options: .atomic)
        } catch {
            logger.error("Failed to write MixnetConfig: \(error.localizedDescription)")
            throw error
        }
    }

    public static func load() throws -> MixnetConfig {
        do {
            let json = try Data(contentsOf: fileURL())
            return try MixnetConfig.from(jsonData: json)
        } catch {
            logger.error("Failed to read MixnetConfig: \(error.localizedDescription)")
            throw error
        }
    }

    public static func delete() throws {
        do {
            let url = try fileURL()
            guard FileManager.default.fileExists(atPath: url.path()) else { return }
            try FileManager.default.removeItem(at: url)
        } catch {
            logger.error("Failed to delete MixnetConfig: \(error.localizedDescription)")
            throw error
        }
    }

    public static func exists() throws -> Bool {
        let url = try fileURL()

        return FileManager.default.fileExists(atPath: url.path())
    }

    /// One-time migration: if no file exists but legacy keychain entry does, copy JSON to file
    /// and delete the keychain item. Safe to call repeatedly — no-op once migrated.
    @discardableResult
    public static func migrateFromKeychainIfNeeded() throws -> Bool {
        let fileExists = try exists()
        guard !fileExists else { return false }

        guard var bundleIdentifier = Bundle.main.bundleIdentifier else { return false }
        if bundleIdentifier.hasSuffix(".network-extension") {
            bundleIdentifier.removeLast(".network-extension".count)
        }

        let query: [CFString: Any] = [
            kSecClass: kSecClassGenericPassword,
            kSecAttrService: bundleIdentifier,
            kSecAttrLabel: legacyKeychainLabel,
            kSecMatchLimit: kSecMatchLimitOne,
            kSecReturnData: true,
            kSecReturnPersistentRef: true
        ]

        var result: CFTypeRef?
        let status = SecItemCopyMatching(query as CFDictionary, &result)
        guard status == errSecSuccess,
              let dict = result as? [CFString: Any],
              let data = dict[kSecValueData] as? Data,
              let ref = dict[kSecValuePersistentRef] as? Data
        else {
            return false
        }

        do {
            let url = try fileURL()
            try data.write(to: url, options: .atomic)
        } catch {
            logger.error("Keychain migration: failed to write file: \(error.localizedDescription)")
            return false
        }

        let deleteStatus = SecItemDelete([kSecValuePersistentRef: ref] as CFDictionary)
        if deleteStatus != errSecSuccess {
            logger.warning("Keychain migration: file written but legacy entry delete returned \(deleteStatus)")
        }
        logger.info("Migrated MixnetConfig from keychain to app-group file")
        return true
    }
}
