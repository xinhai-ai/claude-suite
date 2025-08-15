# CLAUDE.md

## Public Assets Directory

This directory contains public static assets that are served directly by the application.

## Directory Structure

### Application Assets
- **tauri.svg**: Tauri framework logo
- **vite.svg**: Vite build tool logo

## Asset Usage

### Logo Assets
- **tauri.svg**: Used in application about dialog and documentation
- **vite.svg**: Used in development build information

### Asset Serving
- Static assets are served directly from the public directory
- No build processing is applied to these files
- Assets are available at the root URL path
- Suitable for favicons, logos, and static images

## Best Practices

### Asset Organization
- Keep assets organized by type or purpose
- Use descriptive file names
- Optimize images for web use
- Include appropriate alt text for accessibility
- Consider asset size and loading performance

### Asset Optimization
- Use appropriate file formats (SVG for icons, PNG/JPG for photos)
- Compress images without quality loss
- Use modern image formats (WebP) when supported
- Implement lazy loading for large assets
- Consider using CDN for large assets

### Security Considerations
- Scan uploaded assets for malware
- Validate asset file types
- Implement size limits for uploaded assets
- Use proper Content-Type headers
- Consider implementing CSP policies

## Development Notes

### Adding New Assets
- Place assets in the public directory
- Reference assets from the root path (e.g., `/tauri.svg`)
- Assets are automatically included in the build
- No import statements are needed for public assets
- Assets are available in both development and production

### Asset References
- Use absolute paths from root (e.g., `/logo.png`)
- Assets are available at runtime
- Consider using asset URLs in configuration
- Test asset loading in different environments
- Monitor asset loading performance