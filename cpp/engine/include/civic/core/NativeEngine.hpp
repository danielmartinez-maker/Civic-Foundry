#pragma once

#include <cstdint>
#include <memory>
#include <map>
#include <optional>
#include <span>
#include <string>
#include <string_view>

#include <civic/core/AuthoritativeTransactionCheckpoint.hpp>
#include <civic/core/Error.hpp>
#include <civic/core/Kernel.hpp>
#include <civic/persistence/SaveV9.hpp>

namespace civic {

enum class DemandWeightMode : std::uint8_t {
    conservation = 0,
    legacy_rounded = 1,
};

struct EngineConfig final {
    std::uint32_t seed{1};
    std::uint64_t startTick{0};
    SpeedMode speed{SpeedMode::normal};
    DemandWeightMode demand_weight_mode{DemandWeightMode::conservation};

    [[nodiscard]] static EngineConfig legacyCompatibilityConfig(
        std::uint32_t seed,
        std::uint64_t start_tick = 0
    );
};

struct SnapshotBlob final { std::string json; };
struct EventBlob final { std::string json; };

enum class DomainOwnership : std::uint32_t { owned = 1, unowned = 2 };
struct DomainHash final {
    DomainOwnership ownership{DomainOwnership::unowned};
    std::uint32_t version{1};
    std::uint64_t value{};
};

struct NativeEngineTestAccess;

class NativeEngine final {
public:
    [[nodiscard]] static Result<std::unique_ptr<NativeEngine>> create(const EngineConfig&);
    [[nodiscard]] Result<void> submit(std::span<const CommandEnvelope>);
    [[nodiscard]] Result<void> registerSystem(SystemDefinition system);
    [[nodiscard]] Result<void> step(std::uint64_t ticks);
    [[nodiscard]] Result<SnapshotBlob> snapshot() const;
    [[nodiscard]] Result<EventBlob> drainEvents();
    [[nodiscard]] Result<DomainHash> domainHash(std::string_view domain) const;
    [[nodiscard]] Result<void> loadProjectionInput(std::string_view domain, std::string_view json);
    [[nodiscard]] Result<void> loadV9(std::string_view json);
    [[nodiscard]] Result<std::string> saveV9() const;
    [[nodiscard]] std::uint64_t tick() const noexcept { return clock_.tick(); }
    [[nodiscard]] DemandWeightMode demandWeightMode() const noexcept { return demand_weight_mode_; }
    [[nodiscard]] static std::uint64_t fnv1a64(std::string_view bytes) noexcept;

private:
    friend struct NativeEngineTestAccess;

    explicit NativeEngine(const EngineConfig&);
    [[nodiscard]] Result<void> rejectIfFaulted() const;
    [[nodiscard]] std::string kernelCanonicalState() const;

    std::uint32_t seed_{};
    DemandWeightMode demand_weight_mode_{DemandWeightMode::conservation};
    SimulationClock clock_;
    RandomStreamRegistry random_;
    CommandQueue commands_;
    DomainEventJournal events_;
    SystemScheduler scheduler_;
    InvariantRunner invariants_;
    SnapshotRegistry snapshots_;
    AuthoritativeTransactionCheckpoint transaction_checkpoint_;
    std::optional<SaveV9Dto> loaded_save_;
    std::map<std::string, DomainHash, std::less<>> projection_hashes_;
    bool dirty_{true};
    std::optional<Error> fault_;
};

} // namespace civic
