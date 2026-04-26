/**
 * @file interface.hpp
 * @author Ruan Formigoni
 * @brief Interfaces of FlatImage commands
 * 
 * @copyright Copyright (c) 2025 Ruan Formigoni
 */

#pragma once

#include <filesystem>
#include <optional>
#include <set>
#include <string>
#include <vector>

#include "../lib/env.hpp"
#include "../reserved/options.hpp"
#include "../reserved/permissions.hpp"
#include "../reserved/unshare.hpp"
#include "../std/enum.hpp"
#include "../db/bind.hpp"
#include "../db/desktop.hpp"

/**
 * @namespace ns_parser::ns_interface
 * @brief Command interface definitions and argument structures
 *
 * Defines data structures and interfaces for FlatImage command arguments including exec/root
 * execution contexts, permission specifications, environment variables, desktop integration
 * settings, layer operations, bind mounts, and runtime configurations. Provides type-safe
 * argument containers for command execution.
 */
namespace ns_parser::ns_interface
{
  
namespace
{

namespace fs = std::filesystem;

}

ENUM(CmdRootOp, BUILDER, SYSTEM);
ENUM(CmdRootSystemOp, LIST, SET, SHOW);

struct CmdRoot
{
  struct Builder    { std::vector<std::string> args; };
  struct SystemList {};
  struct SystemSet  { std::string name; };
  struct SystemShow {};

  std::variant<Builder, SystemList, SystemSet, SystemShow> sub_cmd;
};

struct CmdExec
{
  std::optional<mode_t> uid;
  std::optional<mode_t> gid;
  std::string program;
  std::vector<std::string> args;
};

ENUM(CmdPermsOp,ADD,CLEAR,DEL,LIST,SET);
struct CmdPerms
{
  using Permission = ns_reserved::ns_permissions::Permission;
  struct Add
  {
    std::set<Permission> permissions;
  };
  struct Clear
  {
  };
  struct Del
  {
    std::set<Permission> permissions;
  };
  struct List
  {
  };
  struct Set
  {
    std::set<Permission> permissions;
  };
  std::variant<Add,Clear,Del,List,Set> sub_cmd;
};

ENUM(CmdEnvOp,ADD,CLEAR,DEL,LIST,SET);
struct CmdEnv
{
  struct Add
  {
    std::vector<std::string> variables;
  };
  struct Clear
  {
  };
  struct Del
  {
    std::vector<std::string> variables;
  };
  struct List
  {
  };
  struct Set
  {
    std::vector<std::string> variables;
  };
  std::variant<Add,Clear,Del,List,Set> sub_cmd;
};

ENUM(CmdDesktopOp,ENTRY,ICON,INTEGRATIONS,MANIFEST,MIMETYPE);
ENUM(CmdDesktopVerb,CLEAR,SET,SHOW);
struct CmdDesktop
{
  using IntegrationItem = ns_db::ns_desktop::IntegrationItem;

  struct Manifest
  {
    struct Set { fs::path path_file_json; };
    struct Show {};
    struct Clear {};
    std::variant<Set,Show,Clear> sub_cmd;
  };

  struct Integrations
  {
    struct Set { std::set<IntegrationItem> items; };
    struct Show {};
    struct Clear {};
    std::variant<Set,Show,Clear> sub_cmd;
  };

  struct Entry
  {
    struct Set { fs::path path_file_desktop; };
    struct Show {};
    struct Clear {};
    std::variant<Set,Show,Clear> sub_cmd;
  };

  struct Mimetype
  {
    struct Set { fs::path path_file_xml; };
    struct Show {};
    struct Clear {};
    std::variant<Set,Show,Clear> sub_cmd;
  };

  struct Icon
  {
    struct Set { fs::path path_file_icon; };
    struct Show {};
    struct Clear {};
    std::variant<Set,Show,Clear> sub_cmd;
  };

  std::variant<Manifest,Integrations,Entry,Mimetype,Icon> sub_cmd;
};

ENUM(CmdBootOp,SET,SHOW,CLEAR);
struct CmdBoot
{
  struct Clear
  {
  };
  struct Set
  {
    std::string program;
    std::vector<std::string> args;
  };
  struct Show
  {
  };
  std::variant<Clear,Set,Show> sub_cmd;
};

ENUM(CmdRemoteOp,SET,SHOW,CLEAR);
struct CmdRemote
{
  struct Clear
  {
  };
  struct Set
  {
    std::string url;
  };
  struct Show
  {
  };
  std::variant<Clear,Set,Show> sub_cmd;
};

ENUM(CmdRecipeOp,FETCH,INFO,INSTALL);
struct CmdRecipe
{
  struct Fetch {};
  struct Info
  {
    std::vector<std::string> recipes;
  };
  struct Install
  {
    std::vector<std::string> recipes;
  };
  std::variant<Fetch,Info,Install> sub_cmd;
};

ENUM(CmdLayerOp,ADD,COMMIT,CREATE,LIST);
ENUM(CmdLayerCommitOp,BINARY,LAYER,FILE);
struct CmdLayer
{
  struct Add
  {
    fs::path path_file_src;
  };
  struct Commit
  {
    struct Binary
    {
    };
    struct Layer
    {
    };
    struct File
    {
      fs::path path_file_dst;
    };
    std::variant<Binary,Layer,File> sub_cmd;
  };
  struct Create
  {
    fs::path path_dir_src;
    fs::path path_file_target;
  };
  struct List
  {
  };
  std::variant<Add,Commit,Create,List> sub_cmd;
};

ENUM(CmdBindOp,ADD,CLEAR,DEL,LIST,SET);
struct CmdBind
{
  struct Binding
  {
    ns_db::ns_bind::Type type;
    fs::path path_src;
    fs::path path_dst;
  };
  struct Add
  {
    std::vector<Binding> bindings;
  };
  struct Clear
  {
  };
  struct Del
  {
    uint64_t index;
  };
  struct List
  {
  };
  struct Set
  {
    std::vector<Binding> bindings;
  };
  std::variant<Add,Clear,Del,List,Set> sub_cmd;
};

ENUM(CmdOptionsOp,ADD,CLEAR,DEL,LIST,SET);
struct CmdOptions
{
  using Option = ns_reserved::ns_options::Option;
  struct Add
  {
    std::set<Option> options;
  };
  struct Clear
  {
  };
  struct Del
  {
    std::set<Option> options;
  };
  struct List
  {
  };
  struct Set
  {
    std::set<Option> options;
  };
  std::variant<Add,Clear,Del,List,Set> sub_cmd;
};

ENUM(CmdInstanceOp,EXEC,LIST);
struct CmdInstance
{
  struct Exec
  {
    int32_t id;
    std::vector<std::string> args;
  };
  struct List
  {
  };
  std::variant<Exec,List> sub_cmd;
};

ENUM(CmdOverlayOp,CLEAR,SET,SHOW);
struct CmdOverlay
{
  struct Clear
  {
  };
  struct Set
  {
    ns_reserved::ns_overlay::OverlayType overlay;
  };
  struct Show
  {
  };
  std::variant<Clear,Set,Show> sub_cmd;
};

ENUM(CmdUnshareOp,ADD,CLEAR,DEL,LIST,SET);
struct CmdUnshare
{
  using Unshare = ns_reserved::ns_unshare::Unshare;
  struct Add
  {
    std::set<Unshare> unshares;
  };
  struct Clear
  {
  };
  struct Del
  {
    std::set<Unshare> unshares;
  };
  struct List
  {
  };
  struct Set
  {
    std::set<Unshare> unshares;
  };
  std::variant<Add,Clear,Del,List,Set> sub_cmd;
};

ENUM(CmdVersionOp,SHORT,FULL,DEPS);
struct CmdVersion
{
  struct Short
  {
    std::string dump()
    {
      return FIM_VERSION;
    }
  };
  struct Full
  {
    Value<std::string> dump()
    {
      ns_db::Db db;
      db("VERSION") = FIM_VERSION;
      db("COMMIT") = FIM_COMMIT;
      db("ROOT_ACTIVE") = ns_env::get_expected("FIM_ROOT_ACTIVE").value_or("");
      db("TIMESTAMP") = FIM_TIMESTAMP;
      return Pop(db.dump());
    }
  };
  struct Deps
  {
    // This placeholder is replaced before compiling
    Value<std::string> dump()
    {
      constexpr static char str_raw_json[] =
      {
        #embed FIM_FILE_META
      };
      return Pop(Pop(ns_db::from_string(str_raw_json)).dump());
    }
  };
  std::variant<Short,Full,Deps> sub_cmd;
};

struct CmdNone
{
};

struct CmdExit
{
};

using CmdType = std::variant<CmdRoot
  , CmdExec
  , CmdPerms
  , CmdEnv
  , CmdDesktop
  , CmdLayer
  , CmdBind
  , CmdOptions
  , CmdBoot
  , CmdRemote
  , CmdRecipe
  , CmdInstance
  , CmdOverlay
  , CmdUnshare
  , CmdNone
  , CmdExit
  , CmdVersion
>;

}