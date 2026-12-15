import Foundation
import ConnectionTypes
import PathManager
import NymVPNLib

// Favorites are a client-side file (`favorites.json` in the group data folder), not daemon
// state — both platforms drive `FavoritesController` directly, through NymVPNLib
extension GatewayWorker {
    func fetchFavorites() async throws -> (entry: [FavoriteSelector], exit: [FavoriteSelector]) {
        let selectors = try await controller().getFavorites()
        return (selectors.entry, selectors.exit)
    }

    func setEntryFavorite(_ favorite: FavoriteSelector, isFavorite: Bool) async throws {
        let controller = try await controller()
        if isFavorite {
            try await controller.addFavoriteEntry(selector: favorite)
        } else {
            try await controller.removeFavoriteEntry(selector: favorite)
        }
    }

    func setExitFavorite(_ favorite: FavoriteSelector, isFavorite: Bool) async throws {
        let controller = try await controller()
        if isFavorite {
            try await controller.addFavoriteExit(selector: favorite)
        } else {
            try await controller.removeFavoriteExit(selector: favorite)
        }
    }

    /// Built per call: the controller caches the file contents at init, so a fresh one is
    /// the cheapest way to stay correct across environment switches and external writes.
    /// Data dir is the group data folder, matching `nym-vpnc`'s `app_data_dir()` — favorites
    /// are not network-scoped.
    private func controller() async throws -> FavoritesController {
        let dataDir = try PathManager.dataFolderURL().path(percentEncoded: false)
        return await FavoritesController.open(dataDir: dataDir)
    }
}
