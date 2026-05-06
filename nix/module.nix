{
  pkgs,
  lib,
  config,
  mig-sw,
  ...
}:
let
  cfg = config.dialo.services.mig-sw;
  t = lib.types;
in
{
  options.dialo.services.mig-sw = {
    enable = lib.mkEnableOption "mig-sw";
    targets = lib.mkOption {
      type = t.listOf (
        t.submodule {
          options = {
            address = lib.mkOption {
              type = t.str;
            };
            port = lib.mkOption {
              type = t.int;
            };
            desiredConfig = lib.mkOption {
              type = t.path;
            };
            patch = lib.mkOption {
              type = t.path;
            };
          };
        }
      );
    };
  };

  config = lib.mkIf cfg.enable {
    systemd.services.secret-service-client = {
      description = "Secret service client";
      wantedBy = [ "multi-user.target" ];

      wants = [
        "network-online.target"
      ];
      after = [
        "network-online.target"
      ];
      unitConfig = {
        StartLimitBurst = 3;
        StartLimitIntervalSec = 60;
      };
      serviceConfig = {
        Type = "oneshot";
        ExecStart = "${mig-sw}/bin/mig-sw client --config '${
          pkgs.writeText "config" (builtins.toJSON { inherit (cfg) targets; })
        }'";
        Restart = "on-failure";
        RestartSec = "5s";
        TimeoutStopSec = "5s";
        TimeoutStartSec = "30s";
      };
    };

    systemd.services.secret-service-server = lib.mkIf cfg.server.enable {
      description = "Secret service server";
      before = [ "multi-user.target" ];

      wants = [ "network-online.target" ];
      after = [ "network-online.target" ];
      path = cfg.server.path ++ [ pkgs.bash ];
      unitConfig = {
        StartLimitBurst = 3;
        StartLimitIntervalSec = 60;
      };
      serviceConfig = {
        DynamicUser = "yes";
        PrivateTmp = true;
        LoadCredential = map (c: "${c.name}:${c.filePath}") cfg.server.credentials;
        StateDirectory = "secret-service-server-state";
        RuntimeDirectory = "secret-service-server-runtime";
        Type = "exec";
        ExecStart = "${mig-sw}/bin/mig-sw server --port ${cfg.server.port} ${
          if cfg.server.root then "--root" else ""
        } --config '${pkgs.writeText "config" (builtins.toJSON { inherit (cfg) secrets hosts; })}'";
        Restart = "on-failure";
        TimeoutStopSec = "5s";
        RestartSec = "60s";
      };
    };
  };
}
