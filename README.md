# Clipboard Parser (C# Version)

This is a C# Console Application that parses the Windows Clipboard History and saves all text and images to a selected directory.

## Prerequisites

*   Windows 10 (Build 19041 or later) or Windows 11.
*   .NET 8.0 SDK (or compatible runtime).
*   **Clipboard History** must be enabled in Windows Settings (`Win + V`).

## How to Run

1.  Open a terminal in this directory.
2.  Run the project:
    ```powershell
    dotnet run
    ```
3.  A folder selection dialog will appear. Choose where you want to save the files.
4.  The tool will iterate through your clipboard history and save:
    *   Text as `.txt` files.
    *   Images as `.png` files.

## Project Structure

*   `Program.cs`: Main application logic.
*   `ClipboardParser.csproj`: Project configuration file.
