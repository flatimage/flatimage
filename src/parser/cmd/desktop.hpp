/**
 * @file desktop.hpp
 * @author Ruan Formigoni
 * @brief Manages the desktop integration
 *
 * @copyright Copyright (c) 2025 Ruan Formigoni
 */

#pragma once

#include <filesystem>
#include <optional>
#include <print>
#include <sstream>

#include "../../std/expected.hpp"
#include "../../db/desktop.hpp"
#include "../../reserved/desktop/entry.hpp"
#include "../../reserved/desktop/icon.hpp"
#include "../../reserved/desktop/manifest.hpp"
#include "../../reserved/desktop/mimetype.hpp"
#include "../../lib/subprocess.hpp"
#include "../../lib/image.hpp"
#include "../../lib/env.hpp"
#include "../../std/filesystem.hpp"
#include "../../macro.hpp"
#include "../../config.hpp"
#include "icon.hpp"

/**
 * @namespace ns_desktop
 * @brief Desktop integration command implementation
 *
 * Implements the fim-desktop command for XDG desktop integration including
 * .desktop file generation, MIME type registration, icon installation at
 * multiple resolutions  and application menu integration. Handles icon
 * extraction, resizing, and proper XDG directory placement.
 */
namespace ns_desktop
{

using IntegrationItem = ns_db::ns_desktop::IntegrationItem;

namespace
{

// MIME type icon
constexpr std::string_view const template_dir_mimetype = "icons/hicolor/{}x{}/mimetypes";
constexpr std::string_view const template_file_mime = "application-flatimage_{}.png";
// Application icon
constexpr std::string_view const template_dir_apps = "icons/hicolor/{}x{}/apps";
constexpr std::string_view const template_file_app = "flatimage_{}.png";
// MIME type icon (scalable)
constexpr std::string_view const template_dir_mime_scalable = "icons/hicolor/scalable/mimetypes";
constexpr std::string_view const template_file_mime_scalable = "application-flatimage_{}.svg";
// Application type icon (scalable)
constexpr std::string_view const template_dir_apps_scalable = "icons/hicolor/scalable/apps";
constexpr std::string_view const template_file_app_scalable = "flatimage_{}.svg";
// PNG target image sizes
constexpr const std::array<uint32_t, 9> arr_sizes {16,22,24,32,48,64,96,128,256};

namespace fs = std::filesystem;


/**
 * @brief Constructs the path to the png icon file
 *
 * @param name_app The flatimage application name
 * @param size The size of the icon, e.g., 32x32, 64x64
 * @return Value<std::pair<fs::path,fs::path>> Paths to the mime type and application icons,
 * or the respective error
 */
[[nodiscard]] Value<std::pair<fs::path,fs::path>> get_path_file_icon_png(std::string_view name_app, uint32_t size)
{
  fs::path path_file_mime = Pop(ns_env::xdg_data_home<fs::path>())
    / std::vformat(template_dir_mimetype, std::make_format_args(size, size))
    / std::vformat(template_file_mime, std::make_format_args(name_app));
  fs::path path_file_app = Pop(ns_env::xdg_data_home<fs::path>())
    / std::vformat(template_dir_apps, std::make_format_args(size, size))
    / std::vformat(template_file_app, std::make_format_args(name_app));
  return std::make_pair(path_file_mime,path_file_app);
}

/**
 * @brief Constructs the path to the svg icon file
 *
 * @param name_app The flatimage application name
 * @return Value<std::pair<fs::path,fs::path>> Paths to the mime type and application icons,
 * or the respective error
 */
[[nodiscard]] Value<std::pair<fs::path,fs::path>> get_path_file_icon_svg(std::string_view name_app)
{
  fs::path path_file_mime = Pop(ns_env::xdg_data_home<fs::path>())
    / template_dir_mime_scalable
    / std::vformat(template_file_mime_scalable, std::make_format_args(name_app));
  fs::path path_file_app = Pop(ns_env::xdg_data_home<fs::path>())
    / template_dir_apps_scalable
    / std::vformat(template_file_app_scalable, std::make_format_args(name_app));
  return std::make_pair(path_file_mime,path_file_app);
}

/**
 * @brief Get the file path to the desktop entry
 *
 * @return Value<fs::path> The path to the desktop entry file, or the respective error
 */
[[nodiscard]] Value<fs::path> get_path_file_desktop(ns_db::ns_desktop::Desktop const& desktop)
{
  auto xdg_data_home = Pop(ns_env::xdg_data_home<fs::path>());
  return xdg_data_home / std::format("applications/flatimage-{}.desktop", desktop.get_name());
}

/**
 * @brief Get the file path to the application specific mimetype file
 *
 * @return Value<fs::path> The path to the mimetype file, or the respective error
 */
[[nodiscard]] Value<fs::path> get_path_file_mimetype(ns_db::ns_desktop::Desktop const& desktop)
{
  fs::path xdg_data_home = Pop(ns_env::xdg_data_home<fs::path>());
  return xdg_data_home / std::format("mime/packages/flatimage-{}.xml", desktop.get_name());
}

/**
 * @brief Get the file path to the generic mimetype file
 *
 * @return Value<fs::path> The path to the generic mimetype file, or the respective error
 */
[[nodiscard]] Value<fs::path> get_path_file_mimetype_generic()
{
  fs::path xdg_data_home = Pop(ns_env::xdg_data_home<fs::path>());
  return xdg_data_home / "mime/packages/flatimage.xml";
}

/**
 * @brief Generates the desktop entry
 *
 * @param desktop Desktop integration class
 * @param path_file_binary Path to the flatimage binary
 * @param os The output stream in which to write the desktop entry
 * @return Value<void> Nothing on success, or the respective error
 */
[[nodiscard]] Value<void> generate_desktop_entry(ns_db::ns_desktop::Desktop const& desktop
  , fs::path const& path_file_binary
  , std::ostream& os)
{
  // Create desktop entry
  os << "[Desktop Entry]" << '\n';
  os << std::format("Name={}", desktop.get_name()) << '\n';
  os << "Type=Application" << '\n';
  os << std::format("Comment=FlatImage distribution of \"{}\"", desktop.get_name()) << '\n';
  os << std::format(R"(Exec="{}" %F)", path_file_binary.string()) << '\n';
  os << std::format("Icon=flatimage_{}", desktop.get_name()) << '\n';
  os << std::format("MimeType=application/flatimage_{};", desktop.get_name()) << '\n';
  os << std::format("Categories={};", ns_string::from_container(desktop.get_categories(), ';'));
  return{};
}

/**
 * @brief Integrates the desktop entry '.desktop'
 *
 * @param desktop Desktop integration class
 * @param path_file_binary Path to the flatimage binary
 * @return Value<void> Nothing on success, or the respective error
 */
[[nodiscard]] Value<void> integrate_desktop_entry(ns_db::ns_desktop::Desktop const& desktop, fs::path const& path_file_binary)
{
  // Create path to entry
  fs::path path_file_desktop = Pop(get_path_file_desktop(desktop));
  // Create parent directories for entry
  Try(fs::create_directories(path_file_desktop.parent_path()));
  // Open desktop file
  std::ofstream file_desktop(path_file_desktop, std::ios::out | std::ios::trunc);
  Ensure(file_desktop.is_open(), "E::Could not open desktop file {}", path_file_desktop);
  // Generate entry
  Pop(generate_desktop_entry(desktop, path_file_binary, file_desktop));
  return {};
}

/**
 * @brief Checks if the mime database should be updated based on `<glob pattern=`
 *
 * @param path_entry_mimetype The path to the mimetype entry
 * @return bool If the mime should be updated or not
 */
[[nodiscard]] inline bool is_update_mime_database(fs::path const& path_file_binary, fs::path const& path_entry_mimetype)
{
  // Update if file does not exist
  return_if(not fs::exists(path_entry_mimetype), true, "D::Update mime due to missing source file");
  // Update if can not open file
  std::ifstream file_mimetype(path_entry_mimetype);
  return_if(not file_mimetype.is_open(), true, "D::Update mime due to unaccessible source file for read");
  // Update if file name has changed
  std::string pattern = std::format(R"(pattern="{}")", path_file_binary.filename().string());
  for (std::string line; std::getline(file_mimetype, line);)
  {
    return_if(line.contains(pattern), false, "D::Mime pattern file name checks");
  } // for
  return true;
}

/**
 * @brief Runs update-mime-database on the current XDG_DATA_HOME diretory
 *
 * @return Value<void> Nothing on success, or the respective error
 */
[[nodiscard]] inline Value<void> update_mime_database()
{
  fs::path xdg_data_home = Pop(ns_env::xdg_data_home());
  fs::path path_bin_mime = Pop(ns_env::search_path("update-mime-database"));
  logger("D::Updating mime database '{}'", xdg_data_home);
  Pop(ns_subprocess::Subprocess(path_bin_mime)
    .with_args(xdg_data_home / "mime")
    .with_streams(ns_subprocess::stream::null(), std::cout, std::cerr)
    .spawn()->wait());
  return {};
}

/**
 * @brief Generates the flatimage generic mime package
 */
[[nodiscard]] inline Value<void> integrate_mime_database_generic()
{
  std::error_code ec;
  fs::path path_file_xml_generic = Pop(get_path_file_mimetype_generic());
  std::ofstream file_xml_generic(path_file_xml_generic, std::ios::out | std::ios::trunc);
  Ensure(file_xml_generic.is_open(), "E::Could not open '{}'", path_file_xml_generic);
  file_xml_generic << R"(<?xml version="1.0" encoding="UTF-8"?>)" << '\n';
  file_xml_generic << R"(<mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info">)" << '\n';
  file_xml_generic << R"(  <mime-type type="application/flatimage">)" << '\n';
  file_xml_generic << R"(    <comment>FlatImage Application</comment>)" << '\n';
  file_xml_generic << R"(    <magic>)" << '\n';
  file_xml_generic << R"(      <match value="ELF" type="string" offset="1">)" << '\n';
  file_xml_generic << R"(        <match value="0x46" type="byte" offset="8">)" << '\n';
  file_xml_generic << R"(          <match value="0x49" type="byte" offset="9">)" << '\n';
  file_xml_generic << R"(            <match value="0x01" type="byte" offset="10"/>)" << '\n';
  file_xml_generic << R"(          </match>)" << '\n';
  file_xml_generic << R"(        </match>)" << '\n';
  file_xml_generic << R"(      </match>)" << '\n';
  file_xml_generic << R"(    </magic>)" << '\n';
  file_xml_generic << R"(    <glob weight="50" pattern="*.flatimage"/>)" << '\n';
  file_xml_generic << R"(    <sub-class-of type="application/x-executable"/>)" << '\n';
  file_xml_generic << R"(    <generic-icon name="application-flatimage"/>)" << '\n';
  file_xml_generic << R"(  </mime-type>)" << '\n';
  file_xml_generic << R"(</mime-info>)" << '\n';
  file_xml_generic.close();
  return {};
}

/**
 * @brief Generates the flatimage app specific mime package
 *
 * @param desktop The desktop object
 * @param path_file_binary The path to the flatimage binary
 * @param os The output stream in which to write the mime package
 */
[[nodiscard]] inline Value<void> generate_mime_database(ns_db::ns_desktop::Desktop const& desktop
  , fs::path const& path_file_binary
  , std::ostream& os
)
{
  os << R"(<?xml version="1.0" encoding="UTF-8"?>)" << '\n';
  os << R"(<mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info">)" << '\n';
  os << std::format(R"(  <mime-type type="application/flatimage_{}">)", desktop.get_name()) << '\n';
  os << R"(    <comment>FlatImage Application</comment>)" << '\n';
  os << std::format(R"(    <glob weight="100" pattern="{}"/>)", path_file_binary.filename().string()) << '\n';
  os << R"(    <sub-class-of type="application/x-executable"/>)" << '\n';
  os << R"(    <generic-icon name="application-flatimage"/>)" << '\n';
  os << R"(  </mime-type>)" << '\n';
  os << R"(</mime-info>)";
  return {};
}

/**
 * @brief Generates the flatimage app specific mime package
 *
 * @param desktop The desktop object
 * @param path_file_binary The path to the flatimage binary
 */
[[nodiscard]] inline Value<void> integrate_mime_database(ns_db::ns_desktop::Desktop const& desktop
  , fs::path const& path_file_binary
)
{
  // Get application specific mimetype location
  fs::path path_file_xml = Pop(get_path_file_mimetype(desktop));
  // Create parent directories
  fs::path path_dir_xml = path_file_xml.parent_path();
  Pop(ns_fs::create_directories(path_dir_xml)
    , "E::Could not create upper mimetype directories: {}", path_dir_xml
  );
  // Check if should update mime database
  if(is_update_mime_database(path_file_binary, path_file_xml) )
  {
    logger("D::Integrating mime database");
  }
  else
  {
    logger("D::Skipping mime database update");
    return {};
  }
  // Create application mimetype file
  std::ofstream file_xml(path_file_xml, std::ios::out | std::ios::trunc);
  Ensure(file_xml.is_open(), "E::Could not open '{}'", path_file_xml);
  Pop(generate_mime_database(desktop,  path_file_binary, file_xml));
  file_xml.close();
  Pop(integrate_mime_database_generic());
  Pop(update_mime_database());
  return {};
}

/**
 * @brief Integrates an svg icon for the flatimage mimetype
 *
 * @param desktop The desktop entry object
 * @param path_file_icon The path to the icon file to integrate
 */
[[nodiscard]] inline Value<void> integrate_icons_svg(ns_db::ns_desktop::Desktop const& desktop, fs::path const& path_file_icon)
{
  // Path to mimetype icon
  auto [path_icon_mimetype, path_icon_app] = Pop(get_path_file_icon_svg(desktop.get_name()));
  Pop(ns_fs::create_directories(path_icon_mimetype.parent_path()));
  Pop(ns_fs::create_directories(path_icon_app.parent_path()));
  auto f_copy_icon = [](fs::path const& path_icon_src, fs::path const& path_icon_dst)
  {
    logger("D::Copy '{}' to '{}'", path_icon_src, path_icon_dst);
    std::error_code ec;
    if (not fs::exists(path_icon_dst, ec)
    and not fs::copy_file(path_icon_src, path_icon_dst, ec))
    {
      logger("E::Could not copy file '{}' to '{}': '{}'"
        , path_icon_src
        , path_icon_dst
        , (ec)? ec.message() : "Unknown error"
      );
    }
  };
  // Copy mimetype and app icons
  f_copy_icon(path_file_icon, path_icon_mimetype);
  f_copy_icon(path_file_icon, path_icon_app);
  return {};
}

/**
 * @brief Integrates PNG icons for the flatimage mimetype
 *
 * @param desktop The desktop entry object
 * @param path_file_icon The path to the icon file to integrate
 */
[[nodiscard]] inline Value<void> integrate_icons_png(ns_db::ns_desktop::Desktop const& desktop, fs::path const& path_file_icon)
{
  std::error_code ec;
  auto f_create_parent = [](fs::path const& path_src) -> Value<void>
  {
    Pop(ns_fs::create_directories(path_src.parent_path()));
    return {};
  };
  for(auto&& size : arr_sizes)
  {
    // Path to mimetype and application icons
    auto [path_icon_mimetype,path_icon_app] = Pop(get_path_file_icon_png(desktop.get_name(), size));
    Pop(f_create_parent(path_icon_mimetype));
    Pop(f_create_parent(path_icon_app));
    // Avoid overwrite
    continue_if(fs::exists(path_icon_mimetype, ec));
    // Copy icon with target widthXheight
    Pop(ns_image::resize(path_file_icon, path_icon_mimetype, size, size));
    // Duplicate icon to app directory
    if (not fs::copy_file(path_icon_mimetype, path_icon_app, fs::copy_options::skip_existing, ec))
    {
      logger("E::Could not copy file '{}': '{}'", path_icon_app, ec.message());
    }
  }
  return {};
}

/**
 * @brief Integrates the svg icon for the 'flatimage' mimetype
 *
 * @return Value<void> Nothing on success or the respective error
 */
[[nodiscard]] inline Value<void> integrate_icon_flatimage()
{
  auto f_write_icon = [](fs::path const& path_src) -> Value<void>
  {
    Pop(ns_fs::create_directories(path_src.parent_path()));
    std::ofstream file_src(path_src, std::ios::out | std::ios::trunc);
    Ensure(file_src.is_open(), "E::Failed to open file '{}'", path_src);
    file_src << ns_icon::FLATIMAGE;
    file_src.close();
    return {};
  };
  fs::path path_dir_xdg = Pop(ns_env::xdg_data_home<fs::path>());
  // Path to mimetype icon
  fs::path path_icon_mime = path_dir_xdg / fs::path{template_dir_mime_scalable} / "application-flatimage.svg";
  Pop(f_write_icon(path_icon_mime));
  // Path to app icon
  fs::path path_icon_app = path_dir_xdg / fs::path{template_dir_apps_scalable} / "flatimage.svg";
  Pop(f_write_icon(path_icon_app));
  return {};
}

/**
 * @brief Integrate flatimage icons in the current $HOME directory
 *
 * @param config FlatImage configuration file
 * @param desktop Desktop object
 * @return Value<void> Nothing on success, or the respective error
 */
[[nodiscard]] inline Value<void> integrate_icons(ns_config::FlatImage const& fim, ns_db::ns_desktop::Desktop const& desktop)
{
  std::error_code ec;
  // Try to get a valid icon path to a png or svg file
  fs::path path_file_icon = ({
    fs::path path_file_icon_png = Pop(get_path_file_icon_png(desktop.get_name(), 64)).second;
    fs::path path_file_icon_svg = Pop(get_path_file_icon_svg(desktop.get_name())).second;
    fs::exists(path_file_icon_png, ec)? path_file_icon_png : path_file_icon_svg;
  });
  // Check for existing integration
  if (fs::exists(path_file_icon, ec))
  {
    logger("D::Icons are integrated, found {}", path_file_icon.string());
    return {};
  }
  Ensure(not ec, "E::Could not check if icon exists: {}", ec.message());
  // Read picture from flatimage binary
  ns_reserved::ns_desktop::ns_icon::Icon icon = Pop(ns_reserved::ns_desktop::ns_icon::read(fim.path.bin.self));
  // Create temporary file to write icon to
  auto path_file_tmp_icon = fim.path.dir.app / std::format("icon.{}", icon.m_ext);
  // Write icon to temporary file
  std::ofstream file_icon(path_file_tmp_icon, std::ios::out | std::ios::trunc);
  Ensure(file_icon.is_open(), "E::Could not open temporary icon file for desktop integration");
  file_icon.write(icon.m_data, icon.m_size);
  file_icon.close();
  // Create icons
  if ( path_file_tmp_icon.string().ends_with(".svg") )
  {
    Pop(integrate_icons_svg(desktop, path_file_tmp_icon));
  }
  else
  {
    Pop(integrate_icons_png(desktop, path_file_tmp_icon));
  }
  Pop(integrate_icon_flatimage());
  // Remove temporary file
  fs::remove(path_file_tmp_icon, ec);
  Ensure(not ec, "E::Could not remove temporary icon file: {}", ec.message());
  return {};
}

/**
 * @brief Reads an icon file, fits it into the reserved slot, and constructs an Icon to write
 *
 * @param fim FlatImage object
 * @param path_file_icon Path to the icon file (.png, .jpg, .jpeg, or .svg)
 * @return Value<Icon> The encoded Icon struct, or the respective error
 */
[[nodiscard]] inline Value<ns_reserved::ns_desktop::ns_icon::Icon> icon_encode(ns_config::FlatImage const& fim
  , fs::path const& path_file_icon)
{
  using Icon = ns_reserved::ns_desktop::ns_icon::Icon;
  // Largest payload the slot can hold: the data member, not the whole reserved range
  constexpr uint64_t capacity = sizeof(Icon::m_data);
  std::error_code ec;
  // Map the source extension to its 3-char tag, rejecting unsupported types
  std::string str_ext = (path_file_icon.extension() == ".svg")? "svg"
    : (path_file_icon.extension() == ".png")? "png"
    : (path_file_icon.extension() == ".jpg" or path_file_icon.extension() == ".jpeg")? "jpg"
    : "";
  Ensure(not str_ext.empty(), "E::Icon extension '{}' is not supported", path_file_icon.extension());
  std::streamsize size_file_icon = fs::file_size(path_file_icon, ec);
  Ensure(not ec, "E::Could not get size of file '{}': {}", path_file_icon, ec.message());
  // The file actually encoded into the slot; replaced by a temporary if a resize is needed
  fs::path path_file_data = path_file_icon;
  // Remove any temporary downscaled icon on every exit path (no scope_exit utility exists)
  std::optional<fs::path> path_file_tmp;
  struct Cleanup
  {
    std::optional<fs::path> const& path;
    ~Cleanup() { if (path) { std::error_code ec_rm; fs::remove(*path, ec_rm); } }
  } cleanup{path_file_tmp};
  // Downscale into a per-instance temporary PNG only when the source is too large for the
  // slot; ns_image::resize rasterizes vector inputs, so an oversized .svg also lands as png
  if (static_cast<uint64_t>(size_file_icon) >= capacity)
  {
    logger("I::Icon '{}' is {} bytes (slot holds {}); downscaling to fit", path_file_icon, size_file_icon, capacity);
    path_file_tmp = fim.path.dir.host_data_tmp / std::format("icon-resized-{}.png", fim.pid);
    Pop(ns_image::resize(path_file_icon, *path_file_tmp, arr_sizes.back(), arr_sizes.back())
      , "E::Could not downscale oversized icon '{}'", path_file_icon
    );
    path_file_data = *path_file_tmp;
    str_ext = "png";
    size_file_icon = fs::file_size(path_file_data, ec);
    Ensure(not ec, "E::Could not get size of file '{}': {}", path_file_data, ec.message());
  }
  Ensure(static_cast<uint64_t>(size_file_icon) < capacity, "E::Icon is too large: '{}' bytes", size_file_icon);
  // Read the (now slot-sized) file straight into the struct
  Icon icon;
  std::memcpy(icon.m_ext, str_ext.data(), std::min(str_ext.size(), sizeof(icon.m_ext)-1));
  std::streamsize bytes = Pop(ns_reserved::read(path_file_data, 0, icon.m_data, size_file_icon));
  Ensure(bytes == size_file_icon
    , "E::Icon read bytes '{}' do not match target size of '{}'", bytes, size_file_icon
  );
  icon.m_size = size_file_icon;
  return icon;
}

} // namespace

/**
 * @brief Integrates flatimage desktop data in current system
 *
 * @param config Flatimage configuration object
 * @return Value<void> Nothing or success, or the respective error
 */
[[nodiscard]] inline Value<void> integrate(ns_config::FlatImage const& fim)
{
  // Deserialize json from binary
  auto str_raw_json = Pop(ns_reserved::ns_desktop::ns_manifest::read(fim.path.bin.self)
    , "E::Could not read desktop json from binary"
  );
  auto desktop = Pop(ns_db::ns_desktop::deserialize(str_raw_json)
    , "D::Missing or misconfigured desktop integration"
  );
  logger("D::Json desktop data: {}", str_raw_json);

  auto const& integrations = desktop.get_integrations();
  auto f_try_erase = [](fs::path const& path) -> bool
  {
    std::error_code ec;
    if (not fs::exists(path, ec)) return false;
    if (fs::remove(path, ec))
    {
      logger("D::Removed file '{}'", path);
      return true;
    }
    if (ec) { logger("E::Could not remove '{}': {}", path, ec.message()); }
    return false;
  };

  // Reconcile desktop entry
  fs::path path_file_desktop = Pop(get_path_file_desktop(desktop));
  if (integrations.contains(IntegrationItem::ENTRY))
  {
    auto str_entry = Pop(ns_reserved::ns_desktop::ns_entry::read(fim.path.bin.self));
    if (not str_entry.empty())
    {
      logger("D::Writing custom desktop entry from override slot");
      Pop(ns_fs::create_directories(path_file_desktop.parent_path()));
      std::ofstream file_desktop(path_file_desktop, std::ios::out | std::ios::trunc);
      Ensure(file_desktop.is_open(), "E::Could not open desktop file {}", path_file_desktop);
      file_desktop << str_entry;
    }
    else
    {
      logger("D::Integrating desktop entry");
      Pop(integrate_desktop_entry(desktop, fim.path.bin.self));
    }
  }
  else
  {
    f_try_erase(path_file_desktop);
  }

  // Reconcile mime database
  fs::path path_file_mimetype = Pop(get_path_file_mimetype(desktop));
  if (integrations.contains(IntegrationItem::MIMETYPE))
  {
    auto str_mimetype = Pop(ns_reserved::ns_desktop::ns_mimetype::read(fim.path.bin.self));
    if (not str_mimetype.empty())
    {
      logger("D::Writing custom mime XML from override slot");
      Pop(ns_fs::create_directories(path_file_mimetype.parent_path()));
      std::ofstream file_mimetype(path_file_mimetype, std::ios::out | std::ios::trunc);
      Ensure(file_mimetype.is_open(), "E::Could not open mimetype file {}", path_file_mimetype);
      file_mimetype << str_mimetype;
      file_mimetype.close();
      Pop(integrate_mime_database_generic());
      Pop(update_mime_database());
    }
    else
    {
      logger("D::Integrating mime database");
      Pop(integrate_mime_database(desktop, fim.path.bin.self));
    }
  }
  else
  {
    if (f_try_erase(path_file_mimetype))
    {
      Pop(update_mime_database());
    }
  }

  // Reconcile icons
  if (integrations.contains(IntegrationItem::ICON))
  {
    auto icon = Pop(ns_reserved::ns_desktop::ns_icon::read(fim.path.bin.self));
    if (icon.m_size == 0)
    {
      logger("W::Icon integration is active but icon slot is empty; skipping");
    }
    else
    {
      logger("D::Integrating desktop icons");
      if (auto ret = integrate_icons(fim, desktop); not ret)
      {
        logger("D::Could not integrate icons: '{}'", ret.error());
      }
    }
  }
  else
  {
    auto icon = Pop(ns_reserved::ns_desktop::ns_icon::read(fim.path.bin.self));
    if (std::string_view(icon.m_ext) == "png")
    {
      for (auto size : arr_sizes)
      {
        auto [path_icon_mime, path_icon_app] = Pop(get_path_file_icon_png(desktop.get_name(), size));
        f_try_erase(path_icon_mime);
        f_try_erase(path_icon_app);
      }
    }
    else
    {
      auto [path_icon_mime, path_icon_app] = Pop(get_path_file_icon_svg(desktop.get_name()));
      f_try_erase(path_icon_mime);
      f_try_erase(path_icon_app);
    }
  }

  // Check if should notify
  if (fim.flags.is_notify)
  {
    // Get bash binary
    fs::path path_file_binary_bash = Pop(ns_env::search_path("bash"));
    // Get possible icon paths
    fs::path path_file_icon = ({
      fs::path path_file_icon_png = Pop(get_path_file_icon_png(desktop.get_name(), 64)).second;
      fs::path path_file_icon_svg = Pop(get_path_file_icon_svg(desktop.get_name())).second;
      Try(fs::exists(path_file_icon_png))? path_file_icon_png : path_file_icon_svg;
    });
    // Path to mimetype icon
    using enum ns_subprocess::Stream;
    ns_subprocess::Subprocess(path_file_binary_bash)
      .with_args("-c", R"(notify-send "$@")", "--")
      .with_args("-i", path_file_icon, std::format("Started '{}' FlatImage", desktop.get_name()))
      .spawn()->wait().discard("E::Failed to send notification");
  }
  else
  {
    logger("D::Notify is disabled");
  }

  return {};
}

/**
 * @brief Resolves icon path or URL to a local file path
 *
 * If the icon is a URL (http:// or https://), downloads it using wget.
 * Otherwise, returns the path as-is.
 *
 * @param fim FlatImage object
 * @param icon_path_or_url Path to local icon file or URL to download from
 * @return Value<fs::path> Path to the icon file (downloaded or original), or error
 */
[[nodiscard]] inline Value<fs::path> setup_resolve_icon(std::string_view icon_path_or_url)
{
  std::string icon_str{icon_path_or_url};
  bool is_url = icon_str.starts_with("http://") or icon_str.starts_with("https://");
  // Check if is a local path
  return_if (not is_url, fs::path{icon_str}, "D::Icon is a local file at '{}'", icon_str);
  // Download remote icon
  logger("D::Icon is an URL: {}", icon_str);
  // Resolve extension from URL (after last dot)
  std::string extension = ({
    auto pos = icon_str.find_last_of('.');
    Ensure(pos != std::string::npos, "E::Could not get icon file extension from url");
    icon_str.substr(pos);
  });
  logger("D::Resolved extension from URL: '{}'", extension);
  // Find wget binary
  fs::path path_bin_wget = Pop(ns_env::search_path("wget"));
  // Create temporary file path for downloaded icon
  fs::path path_file_icon_downloaded = fs::temp_directory_path() / ("icon" + extension);
  // Download the icon using wget
  auto child = ns_subprocess::Subprocess(path_bin_wget)
    .with_args(icon_str, "-O", path_file_icon_downloaded)
    .with_stdio(ns_subprocess::Stream::Inherit)
    .spawn();
  Ensure(child, "E::Failed to spawn wget process");
  // Check return code
  return_if (int exit_code = child->wait().value_or(-1); exit_code != 0
    , Error("E::wget failed with exit code: {} for URL: {}", exit_code, icon_str);
  );
  logger("D::Successfully downloaded icon to: {}", path_file_icon_downloaded);
  return path_file_icon_downloaded;
}

/**
 * @brief Stores the desktop manifest JSON and the icon bytes derived from its 'icon' field
 *
 * @param fim FlatImage object
 * @param path_file_json_src Path to the json which contains configuration data
 * @return Value<void> Nothing on success, or the respective error
 */
[[nodiscard]] inline Value<void> manifest_set(ns_config::FlatImage const& fim, fs::path const& path_file_json_src)
{
  std::ifstream file_json_src{path_file_json_src};
  return_if(not file_json_src.is_open()
    , Error("E::Failed to open file '{}' for desktop integration", path_file_json_src)
  );
  auto desktop = Pop(ns_db::ns_desktop::deserialize(file_json_src), "E::Failed to deserialize json");
  Ensure(not desktop.get_name().contains('/'), "E::Application name cannot contain the '/' character");
  auto icon_path_or_url = Pop(desktop.get_path_file_icon(), "E::Could not retrieve icon path field from json");
  fs::path path_file_icon = Pop(setup_resolve_icon(icon_path_or_url.string()), "E::Failed to resolve icon path or URL");
  ns_reserved::ns_desktop::ns_icon::Icon icon = Pop(icon_encode(fim, path_file_icon), "E::Failed to encode icon");
  Pop(ns_reserved::ns_desktop::ns_icon::write(fim.path.bin.self, icon), "E::Could not write image data");
  auto str_raw_json = Pop(ns_db::ns_desktop::serialize(desktop), "E::Failed to serialize desktop integration");
  auto db = Pop(ns_db::from_string(str_raw_json), "E::Could not parse serialized json source");
  Ensure(db.erase("icon"), "E::Could not erase icon field");
  Pop(ns_reserved::ns_desktop::ns_manifest::write(fim.path.bin.self, Pop(db.dump())));
  return {};
}

/**
 * @brief Reads the stored manifest JSON
 *
 * @param fim FlatImage object
 * @return Value<std::string> The stored JSON (empty string if slot is empty), or the respective error
 */
[[nodiscard]] inline Value<std::string> manifest_show(ns_config::FlatImage const& fim)
{
  return ns_reserved::ns_desktop::ns_manifest::read(fim.path.bin.self);
}

/**
 * @brief Wipes the stored manifest JSON
 *
 * @param fim FlatImage object
 * @return Value<void> Nothing on success, or the respective error
 */
[[nodiscard]] inline Value<void> manifest_clear(ns_config::FlatImage const& fim)
{
  Pop(ns_reserved::ns_desktop::ns_manifest::write(fim.path.bin.self, ""));
  return {};
}

/**
 * @brief Replaces the active integrations set stored inside the manifest JSON
 *
 * @param fim FlatImage object
 * @param set_integrations Items to mark as active
 * @return Value<void> Nothing on success, or the respective error
 */
[[nodiscard]] inline Value<void> integrations_set(ns_config::FlatImage const& fim, std::set<IntegrationItem> set_integrations)
{
  auto str_json = Pop(ns_reserved::ns_desktop::ns_manifest::read(fim.path.bin.self));
  auto desktop = str_json.empty()
    ? ns_db::ns_desktop::Desktop{}
    : Pop(ns_db::ns_desktop::deserialize(str_json));
  desktop.set_integrations(set_integrations);
  auto str_raw_json = Pop(ns_db::ns_desktop::serialize(desktop));
  Pop(ns_reserved::ns_desktop::ns_manifest::write(fim.path.bin.self, str_raw_json));
  return {};
}

/**
 * @brief Reads the active integrations set from the manifest JSON
 *
 * @param fim FlatImage object
 * @return Value<std::set<IntegrationItem>> The active items, or the respective error
 */
[[nodiscard]] inline Value<std::set<IntegrationItem>> integrations_show(ns_config::FlatImage const& fim)
{
  auto str_json = Pop(ns_reserved::ns_desktop::ns_manifest::read(fim.path.bin.self));
  if (str_json.empty()) { return std::set<IntegrationItem>{}; }
  auto desktop = Pop(ns_db::ns_desktop::deserialize(str_json));
  return desktop.get_integrations();
}

/**
 * @brief Empties the active integrations set inside the manifest JSON
 *
 * @param fim FlatImage object
 * @return Value<void> Nothing on success, or the respective error
 */
[[nodiscard]] inline Value<void> integrations_clear(ns_config::FlatImage const& fim)
{
  auto str_json = Pop(ns_reserved::ns_desktop::ns_manifest::read(fim.path.bin.self));
  if (str_json.empty()) { return Value<void>{}; }
  auto desktop = Pop(ns_db::ns_desktop::deserialize(str_json));
  desktop.set_integrations({});
  auto str_raw_json = Pop(ns_db::ns_desktop::serialize(desktop));
  Pop(ns_reserved::ns_desktop::ns_manifest::write(fim.path.bin.self, str_raw_json));
  return {};
}

/**
 * @brief Stores user-provided .desktop content as an entry override
 *
 * @param fim FlatImage object
 * @param path_file_desktop Path to the .desktop file to read
 * @return Value<void> Nothing on success, or the respective error
 */
[[nodiscard]] inline Value<void> entry_set(ns_config::FlatImage const& fim, fs::path const& path_file_desktop)
{
  std::ifstream file_desktop(path_file_desktop);
  Ensure(file_desktop.is_open(), "E::Could not open '{}'", path_file_desktop);
  std::stringstream ss;
  ss << file_desktop.rdbuf();
  Pop(ns_reserved::ns_desktop::ns_entry::write(fim.path.bin.self, ss.str()));
  return {};
}

/**
 * @brief Reads the stored .desktop override content
 *
 * @param fim FlatImage object
 * @return Value<std::string> The stored content (empty if slot is empty), or the respective error
 */
[[nodiscard]] inline Value<std::string> entry_show(ns_config::FlatImage const& fim)
{
  return ns_reserved::ns_desktop::ns_entry::read(fim.path.bin.self);
}

/**
 * @brief Wipes the .desktop override slot
 *
 * @param fim FlatImage object
 * @return Value<void> Nothing on success, or the respective error
 */
[[nodiscard]] inline Value<void> entry_clear(ns_config::FlatImage const& fim)
{
  Pop(ns_reserved::ns_desktop::ns_entry::write(fim.path.bin.self, ""));
  return {};
}

/**
 * @brief Stores user-provided MIME XML as a mimetype override
 *
 * @param fim FlatImage object
 * @param path_file_xml Path to the XML file to read
 * @return Value<void> Nothing on success, or the respective error
 */
[[nodiscard]] inline Value<void> mimetype_set(ns_config::FlatImage const& fim, fs::path const& path_file_xml)
{
  std::ifstream file_xml(path_file_xml);
  Ensure(file_xml.is_open(), "E::Could not open '{}'", path_file_xml);
  std::stringstream ss;
  ss << file_xml.rdbuf();
  Pop(ns_reserved::ns_desktop::ns_mimetype::write(fim.path.bin.self, ss.str()));
  return {};
}

/**
 * @brief Reads the stored MIME XML override content
 *
 * @param fim FlatImage object
 * @return Value<std::string> The stored content (empty if slot is empty), or the respective error
 */
[[nodiscard]] inline Value<std::string> mimetype_show(ns_config::FlatImage const& fim)
{
  return ns_reserved::ns_desktop::ns_mimetype::read(fim.path.bin.self);
}

/**
 * @brief Wipes the MIME XML override slot
 *
 * @param fim FlatImage object
 * @return Value<void> Nothing on success, or the respective error
 */
[[nodiscard]] inline Value<void> mimetype_clear(ns_config::FlatImage const& fim)
{
  Pop(ns_reserved::ns_desktop::ns_mimetype::write(fim.path.bin.self, ""));
  return {};
}

/**
 * @brief Replaces the icon stored in the icon slot with the bytes of the given file
 *
 * @param fim FlatImage object
 * @param path_file_icon Path to the icon file (.png, .jpg, .jpeg, or .svg)
 * @return Value<void> Nothing on success, or the respective error
 */
[[nodiscard]] inline Value<void> icon_set(ns_config::FlatImage const& fim, fs::path const& path_file_icon)
{
  ns_reserved::ns_desktop::ns_icon::Icon icon = Pop(icon_encode(fim, path_file_icon), "E::Failed to encode icon");
  Pop(ns_reserved::ns_desktop::ns_icon::write(fim.path.bin.self, icon), "E::Could not write image data");
  return {};
}

/**
 * @brief Writes the stored icon bytes to standard output (binary)
 *
 * @param fim FlatImage object
 * @return Value<void> Nothing on success, or the respective error
 */
[[nodiscard]] inline Value<void> icon_show(ns_config::FlatImage const& fim)
{
  ns_reserved::ns_desktop::ns_icon::Icon icon = Pop(ns_reserved::ns_desktop::ns_icon::read(fim.path.bin.self));
  if (icon.m_size > 0)
  {
    std::cout.write(icon.m_data, icon.m_size);
  }
  return {};
}

/**
 * @brief Wipes the icon slot
 *
 * @param fim FlatImage object
 * @return Value<void> Nothing on success, or the respective error
 */
[[nodiscard]] inline Value<void> icon_clear(ns_config::FlatImage const& fim)
{
  ns_reserved::ns_desktop::ns_icon::Icon icon{};
  Pop(ns_reserved::ns_desktop::ns_icon::write(fim.path.bin.self, icon));
  return {};
}

} // namespace ns_desktop

/* vim: set expandtab fdm=marker ts=2 sw=2 tw=100 et :*/