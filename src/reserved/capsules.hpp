/**
 * @file capsules.hpp
 * @author Ruan Formigoni
 * @brief Manages the capsules reserved space
 *
 * @copyright Copyright (c) 2026 Ruan Formigoni
 */

#pragma once

#include <map>
#include <cstring>
#include <set>
#include <ranges>

#include "reserved.hpp"
#include "../std/enum.hpp"
#include "../std/expected.hpp"

/**
 * @namespace ns_reserved::ns_capsules
 * @brief Capsule bitfield management in reserved space
 *
 * Stores enabled capsules as a uint64_t bitfield. A capsule is an opt-in shape
 * that brings a slice of the host's userspace into the sandbox at launch time
 * (the GPU userspace stack, the audio userspace stack, and similar) via
 * flatcapsule. Capsules layer on top of the matching kernel-side permission
 * (Permission::GPU exposes /dev/dri while Capsule::GPU brings the host's
 * libGL/libvulkan/ld-linux closure; Permission::AUDIO binds the host's
 * pulse/pipewire sockets while Capsule::AUDIO brings the host's libpulse/
 * libasound/libpipewire client libs and the ALSA bridge plugins).
 */
namespace ns_reserved::ns_capsules
{

namespace
{

namespace fs = std::filesystem;

}

// Capsule bits
using Bits = uint64_t;

// Capsules as fields. Sorted alphabetically (matching the existing
// `Permission` enum's order); bit positions are name-keyed in
// `capsule_mask` so existing GPU bits stay at their position regardless
// of alphabetical ordering on the enum.
ENUM(Capsule,ALL,AUDIO,GPU);

// Corresponding bit position index. Bits are name-keyed and stable
// across capsule additions: GPU keeps bit 0 even after AUDIO joined the
// enum, AUDIO takes the next free bit (1).
inline std::map<Capsule,Bits> const capsule_mask =
{
  {Capsule::GPU, Bits{1} << 0},
  {Capsule::AUDIO, Bits{1} << 1},
};

/**
 * @brief Sets a bit capsule with the target value
 *
 * @param bits Capsule bits
 * @param capsule Capsule to change in the bits
 * @param value Value to set the target capsule
 * @return Value<void> Nothing on success, or the respective error
 */
[[nodiscard]] inline Value<void> bit_set(Bits& bits, Capsule const& capsule, bool value) noexcept
{
  auto it = capsule_mask.find(capsule);
  Ensure(it != capsule_mask.end(), "E::Capsule '{}' not found", capsule);
  Bits mask = it->second;
  if (value) { bits |= mask;  }
  else       { bits &= ~mask; }
  return {};
}

/**
 * @brief Creates a set of lowercase string capsule representations
 *
 * @param bits Capsule bits
 * @return std::set<std::string> The string capsule list
 */
[[nodiscard]] inline std::set<std::string> to_strings(Bits const& bits) noexcept
{
  std::set<std::string> out;
  for(auto&& [capsule,mask] : capsule_mask)
  {
    if(bits & mask)
    {
      std::string str = capsule;
      std::ranges::transform(str, str.begin(), ::tolower);
      out.insert(str);
    }
  }
  return out;
}

/**
 * @brief Write the Bits struct to the given binary
 *
 * @param path_file_binary Binary in which to write the Bits struct
 * @param bits The bits struct to write into the binary
 * @return Value<void> Nothing on success, or the respective error
 */
inline Value<void> write(fs::path const& path_file_binary, Bits const& bits) noexcept
{
  static_assert(sizeof(Bits) == sizeof(uint64_t), "Bits size must be 8 bytes");
  uint64_t offset_begin = ns_reserved::FIM_RESERVED_OFFSET_CAPSULES_BEGIN;
  uint64_t offset_end = ns_reserved::FIM_RESERVED_OFFSET_CAPSULES_END;
  return ns_reserved::write(path_file_binary, offset_begin, offset_end, reinterpret_cast<char const*>(&bits), sizeof(bits));
}

/**
 * @brief Read the Bits struct from the given binary
 *
 * @param path_file_binary Binary which to read the Bits struct from
 * @return The Bits struct on success, or the respective error
 */
inline Value<Bits> read(fs::path const& path_file_binary) noexcept
{
  static_assert(sizeof(Bits) == sizeof(uint64_t), "Bits size must be 8 bytes");
  uint64_t offset_begin = ns_reserved::FIM_RESERVED_OFFSET_CAPSULES_BEGIN;
  uint64_t size = ns_reserved::FIM_RESERVED_OFFSET_CAPSULES_END - offset_begin;
  constexpr size_t const size_bits = sizeof(Bits);
  Ensure(size_bits == size, "E::Trying to read an exceeding number of bytes: {} vs {}", size_bits, size);
  Bits bits;
  Pop(ns_reserved::read(path_file_binary, offset_begin, reinterpret_cast<char*>(&bits), size_bits));
  return bits;
}

/**
 * @brief Manages FlatImage capsules stored in reserved space
 */
class Capsules
{
  private:
    fs::path m_path_file_binary;

    Value<void> set_capsules(Bits bits, std::set<Capsule> const& capsules, bool value)
    {
      if(capsules.contains(Capsule::NONE))
      {
        return Error("E::Invalid capsule 'NONE'");
      }
      if(capsules.contains(Capsule::ALL))
      {
        Ensure(capsules.size() <= 1, "E::Capsule 'all' should not be used with others");
        return this->set_all(true);
      }
      for(Capsule const& capsule : capsules)
      {
        Pop(bit_set(bits, capsule, value));
      };
      Pop(write(m_path_file_binary, bits));
      return {};
    }
  public:
    /**
     * @brief Constructs a Capsules manager for the given binary
     * @param path_file_binary Path to the FlatImage binary file
     */
    Capsules(fs::path const& path_file_binary)
      : m_path_file_binary(path_file_binary)
    {}

    /**
     * @brief Sets all capsules to the specified value
     * @param value True to enable all capsules, false to disable
     * @return Value<void> Success or error
     */
    [[nodiscard]] inline Value<void> set_all(bool value)
    {
      auto capsules = capsule_mask
        | std::views::transform([](auto&& e){ return e.first; })
        | std::views::filter([](auto&& e){ return e != Capsule::ALL; })
        | std::ranges::to<std::set<Capsule>>();
      return set_capsules(Bits{}, capsules, value);
    }

    /**
     * @brief Sets the specified capsules (replaces existing)
     * @param capsules Set of capsules to enable
     * @return Value<void> Success or error
     */
    [[nodiscard]] inline Value<void> set(std::set<Capsule> const& capsules)
    {
      return set_capsules(Bits{}, capsules, true);
    }

    /**
     * @brief Adds capsules to existing configuration
     * @param capsules Set of capsules to add
     * @return Value<void> Success or error
     */
    [[nodiscard]] inline Value<void> add(std::set<Capsule> const& capsules)
    {
      return set_capsules(Pop(read(m_path_file_binary)), capsules, true);
    }

    /**
     * @brief Removes capsules from existing configuration
     * @param capsules Set of capsules to remove
     * @return Value<void> Success or error
     */
    [[nodiscard]] inline Value<void> del(std::set<Capsule> const& capsules)
    {
      return set_capsules(Pop(read(m_path_file_binary)), capsules, false);
    }

    /**
     * @brief Checks if a specific capsule is enabled
     * @param capsule Capsule to check
     * @return True if the capsule is enabled, false otherwise
     */
    [[nodiscard]] inline bool contains(Capsule const& capsule) const noexcept
    {
      return_if(capsule == Capsule::NONE or capsule == Capsule::ALL, false);
      Bits bits = read(m_path_file_binary).value_or(0);
      auto it = capsule_mask.find(capsule);
      return_if(it == capsule_mask.end(), false);
      return (bits & it->second) != 0;
    }

    /**
     * @brief Converts enabled capsules to string representations
     * @return Value containing a set of capsule names
     */
    [[nodiscard]] inline Value<std::set<std::string>> to_strings() const noexcept
    {
      return ::ns_reserved::ns_capsules::to_strings(Pop(read(m_path_file_binary)));
    }
};

} // namespace ns_reserved::ns_capsules

/* vim: set expandtab fdm=marker ts=2 sw=2 tw=100 et :*/
