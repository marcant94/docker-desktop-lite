Name:           docker-desktop-lite
Version:        0.1.0
Release:        1%{?dist}
Summary:        Lightweight Docker desktop manager focused on reclaiming disk space
License:        MIT OR Apache-2.0
URL:            https://github.com/TU_USUARIO/docker-desktop-lite
Source0:        %{url}/archive/refs/tags/v%{version}.tar.gz
BuildRequires:  rust, cargo, libX11-devel, mesa-libGL-devel

%description
Gestor de Docker de escritorio, ligero, en español e inglés, con tema
claro/oscuro y enfocado en liberar espacio (imágenes, volúmenes y caché de builds).

%prep
%autosetup -n %{name}-%{version}

%build
cargo build --release --locked

%install
install -Dm755 target/release/%{name} %{buildroot}%{_bindir}/%{name}

%files
%{_bindir}/%{name}

%changelog
* Thu Oct 29 2026 Packager <tu@email> - 0.1.0-1
- Initial package
